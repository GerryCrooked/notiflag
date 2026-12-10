//! Microsoft Graph with the app registration of the customer's own tenant.
//!
//! Sign-in with a certificate (client assertion, RS256) or – older setups – a client secret.
//! The private key is read from a file once at start and kept in memory; it is never written
//! to the database or a log. Tokens are cached until shortly before they expire.

use crate::store::now;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::{rand::SystemRandom, signature};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};
use tokio::sync::Mutex;

pub enum Credential {
    /// RSA key (PKCS#8) and the SHA-256 thumbprint of its certificate.
    Certificate {
        key: Box<signature::RsaKeyPair>,
        thumbprint: String,
    },
    Secret(String),
}

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print key material.
        f.write_str(match self {
            Credential::Certificate { .. } => "Certificate",
            Credential::Secret(_) => "Secret",
        })
    }
}

/// PEM blocks of one kind, decoded.
fn pem_blocks(pem: &str, label: &str) -> Vec<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let mut out = Vec::new();
    let mut rest = pem;
    while let Some(start) = rest.find(&begin) {
        let body = &rest[start + begin.len()..];
        let Some(stop) = body.find(&end) else { break };
        let b64: String = body[..stop].chars().filter(|c| !c.is_whitespace()).collect();
        if let Ok(der) = base64::engine::general_purpose::STANDARD.decode(b64) {
            out.push(der);
        }
        rest = &body[stop + end.len()..];
    }
    out
}

impl Credential {
    /// One PEM file with the private key (`PRIVATE KEY`, PKCS#8) and the certificate, as
    /// scripts/setup-entra.sh writes it.
    pub fn from_pem(pem: &str) -> Result<Self, String> {
        let key = pem_blocks(pem, "PRIVATE KEY").into_iter().next().ok_or(
            "no \"BEGIN PRIVATE KEY\" block (PKCS#8). Convert with: openssl pkcs8 -topk8 -nocrypt -in old.key",
        )?;
        let cert = pem_blocks(pem, "CERTIFICATE").into_iter().next().ok_or("no \"BEGIN CERTIFICATE\" block")?;
        let key = signature::RsaKeyPair::from_pkcs8(&key).map_err(|e| format!("private key: {e} (RSA required)"))?;
        Ok(Credential::Certificate { key: Box::new(key), thumbprint: URL_SAFE_NO_PAD.encode(Sha256::digest(&cert)) })
    }

    pub fn from_file(path: &str) -> Result<Self, String> {
        let pem = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        Self::from_pem(&pem).map_err(|e| format!("{path}: {e}"))
    }
}

/// A signed client assertion (RFC 7523) for the token endpoint `audience`.
pub fn assertion(
    key: &signature::RsaKeyPair,
    thumbprint: &str,
    client_id: &str,
    audience: &str,
) -> Result<String, String> {
    let t = now();
    let header = json!({"alg": "RS256", "typ": "JWT", "x5t#S256": thumbprint});
    let claims = json!({
        "aud": audience, "iss": client_id, "sub": client_id,
        "jti": uuid::Uuid::new_v4().to_string(), "iat": t, "nbf": t - 30, "exp": t + 300,
    });
    let input =
        format!("{}.{}", URL_SAFE_NO_PAD.encode(header.to_string()), URL_SAFE_NO_PAD.encode(claims.to_string()));
    let mut sig = vec![0; key.public().modulus_len()];
    key.sign(&signature::RSA_PKCS1_SHA256, &SystemRandom::new(), input.as_bytes(), &mut sig)
        .map_err(|_| "signing the client assertion failed".to_string())?;
    Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig)))
}

pub struct Graph {
    pub tenant: String,
    pub client_id: String,
    pub login_url: String,
    pub graph_url: String,
    credential: Credential,
    http: reqwest::Client,
    token: Arc<Mutex<Option<(String, i64)>>>,
}

impl std::fmt::Debug for Graph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Graph({}, {}, {:?})", self.tenant, self.client_id, self.credential)
    }
}

/// Graph's or the sign-in's error text on one line, complete: the AADSTS code and, at its end, the
/// trace and correlation ID are what Microsoft's support asks for.
fn why(body: &Value) -> String {
    let text =
        body.pointer("/error/message").or_else(|| body.get("error_description")).and_then(Value::as_str).unwrap_or("");
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(2000).collect()
}

impl Graph {
    pub fn new(tenant: &str, client_id: &str, credential: Credential, login_url: &str, graph_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("notiflag/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("http client");
        Graph {
            tenant: tenant.to_string(),
            client_id: client_id.to_string(),
            login_url: login_url.trim_end_matches('/').to_string(),
            graph_url: graph_url.trim_end_matches('/').to_string(),
            credential,
            http,
            token: Arc::new(Mutex::new(None)),
        }
    }

    pub fn uses_certificate(&self) -> bool {
        matches!(self.credential, Credential::Certificate { .. })
    }

    /// An app-only token for Graph, from the cache when it is still valid for two minutes.
    pub async fn token(&self) -> Result<String, String> {
        let mut cached = self.token.lock().await;
        if let Some((value, expires)) = cached.as_ref() {
            if *expires > now() {
                return Ok(value.clone());
            }
        }
        let url = format!("{}/{}/oauth2/v2.0/token", self.login_url, self.tenant);
        let scope = format!("{}/.default", self.graph_url);
        let mut form = vec![
            ("grant_type", "client_credentials".to_string()),
            ("client_id", self.client_id.clone()),
            ("scope", scope),
        ];
        match &self.credential {
            Credential::Certificate { key, thumbprint } => {
                form.push(("client_assertion_type", "urn:ietf:params:oauth:client-assertion-type:jwt-bearer".into()));
                form.push(("client_assertion", assertion(key, thumbprint, &self.client_id, &url)?));
            }
            Credential::Secret(secret) => form.push(("client_secret", secret.clone())),
        }
        let res = self.http.post(&url).form(&form).send().await.map_err(|e| format!("sign-in: {e}"))?;
        let status = res.status();
        let body: Value = res.json().await.map_err(|e| format!("sign-in: {status}: {e}"))?;
        if !status.is_success() {
            // AADSTS codes tell admins what is wrong (certificate not uploaded, wrong tenant …).
            return Err(format!("sign-in failed ({status}): {}", why(&body)));
        }
        let value = body.get("access_token").and_then(Value::as_str).ok_or("sign-in: no access_token")?.to_string();
        let lifetime = body.get("expires_in").and_then(Value::as_i64).unwrap_or(3600);
        *cached = Some((value.clone(), now() + lifetime - 120));
        Ok(value)
    }

    /// GET on Graph (`path` from `/v1.0/…`, or a complete nextLink). Waits as told on 429 and
    /// 503/504 (Retry-After, at most three times), so throttling slows the sync down instead of
    /// failing it. `eventual` adds `ConsistencyLevel: eventual` for $search and $count.
    pub async fn get(&self, path: &str, eventual: bool) -> Result<Value, String> {
        let url = if path.starts_with("https://") || path.starts_with("http://") {
            if !path.starts_with(&self.graph_url) {
                return Err("Graph returned a link to another host".into());
            }
            path.to_string()
        } else {
            format!("{}{path}", self.graph_url)
        };
        let mut attempt = 0;
        loop {
            let token = self.token().await?;
            let mut req = self.http.get(&url).bearer_auth(&token);
            if eventual {
                req = req.header("ConsistencyLevel", "eventual");
            }
            let res = req.send().await.map_err(|e| format!("Graph: {e}"))?;
            let status = res.status();
            if matches!(status.as_u16(), 429 | 503 | 504) && attempt < 3 {
                attempt += 1;
                let wait = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .unwrap_or(10 * attempt)
                    .clamp(1, 120);
                tokio::time::sleep(Duration::from_secs(wait)).await;
                continue;
            }
            if status.as_u16() == 401 && attempt == 0 {
                // Token revoked or rotated: sign in again once.
                *self.token.lock().await = None;
                attempt += 1;
                continue;
            }
            let body: Value = res.json().await.map_err(|e| format!("Graph: {status}: {e}"))?;
            if !status.is_success() {
                return Err(format!("Graph answered {status}: {}", why(&body)));
            }
            return Ok(body);
        }
    }

    /// All pages of a collection, up to `limit` entries.
    pub async fn list(&self, path: &str, eventual: bool, limit: usize) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        let mut next = Some(path.to_string());
        while let Some(url) = next.take() {
            let body = self.get(&url, eventual).await?;
            out.extend(body.get("value").and_then(Value::as_array).cloned().unwrap_or_default());
            if out.len() >= limit {
                return Err(format!("more than {limit} entries"));
            }
            next = body.get("@odata.nextLink").and_then(Value::as_str).map(str::to_owned);
        }
        Ok(out)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A fresh RSA key from openssl plus a stand-in certificate block (only its hash is used).
    /// Generated per run, so no key material lives in the repository.
    pub fn test_pem() -> String {
        static PEM: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        PEM.get_or_init(|| {
            let out = std::process::Command::new("openssl")
                .args(["genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"])
                .output()
                .expect("these tests need the openssl command");
            let key = String::from_utf8(out.stdout).unwrap();
            format!("{key}-----BEGIN CERTIFICATE-----\nTm90IGEgcmVhbCBjZXJ0aWZpY2F0ZQ==\n-----END CERTIFICATE-----\n")
        })
        .clone()
    }

    #[test]
    fn sign_in_errors_stay_complete() {
        let long = "Review the documentation. ".repeat(20);
        let text = format!("AADSTS700027: not registered. {long}\r\nTrace ID: t-1\r\nCorrelation ID: c-1");
        let shown = why(&json!({"error": "invalid_client", "error_description": text}));
        assert!(shown.starts_with("AADSTS700027: ") && shown.ends_with("Trace ID: t-1 Correlation ID: c-1"), "{shown}");
        assert_eq!(why(&json!({"error": {"message": "Insufficient privileges"}})), "Insufficient privileges");
        assert_eq!(why(&json!({})), "");
    }

    #[test]
    fn pem_with_key_and_certificate_loads() {
        let c = Credential::from_pem(&test_pem()).unwrap();
        assert!(matches!(c, Credential::Certificate { .. }));
        assert!(Credential::from_pem("-----BEGIN CERTIFICATE-----\nAA==\n-----END CERTIFICATE-----").is_err());
    }

    #[test]
    fn assertion_is_signed_and_names_the_certificate() {
        let Credential::Certificate { key, thumbprint } = Credential::from_pem(&test_pem()).unwrap() else { panic!() };
        let jwt = assertion(&key, &thumbprint, "cid", "https://login/t/oauth2/v2.0/token").unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(header["alg"], "RS256");
        assert_eq!(header["x5t#S256"], thumbprint);
        assert_eq!(claims["iss"], "cid");
        assert_eq!(claims["aud"], "https://login/t/oauth2/v2.0/token");
        // The signature verifies with the public key.
        let public = signature::UnparsedPublicKey::new(&signature::RSA_PKCS1_2048_8192_SHA256, key.public().as_ref());
        let sig = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
        public.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig).unwrap();
    }
}
