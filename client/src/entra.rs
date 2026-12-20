//! Entra ID identity of the session, without a prompt.
//!
//! The Web Account Manager (WAM) of Windows hands out a token for the signed-in Entra account
//! (Entra-joined or hybrid-joined computer, primary refresh token). The server verifies its
//! signature; only then do `entra-*` recipients match. The token is kept in memory, never
//! written anywhere. Nothing is shown to the user: if a silent request fails, the client simply
//! runs without an Entra identity.

use base64::{
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
    Engine,
};
use std::ptr::null_mut;
use windows::{
    core::HSTRING,
    Security::Authentication::Web::Core::{WebAuthenticationCoreManager, WebTokenRequest, WebTokenRequestStatus},
};
use windows_sys::Win32::NetworkManagement::NetManagement::{
    NetFreeAadJoinInformation, NetGetAadJoinInformation, DSREG_JOIN_INFO,
};

const PROVIDER: &str = "https://login.microsoft.com";
/// Only to find the account provider; each request then names the tenant (see `COMPAT`).
const AUTHORITY: &str = "organizations";

/// The scope the token is requested for: the app's own scope by name. `<client-id>/.default`
/// does not work here: for an app asking for itself, Entra answers with the Graph scopes
/// (scp User.Read), which the server refuses.
pub fn scope(client_id: &str) -> String {
    format!("api://{client_id}/notiflag.client")
}

/// Every request asks the Entra plugin of WAM for v2.0 behaviour, as MSAL does; without it the
/// plugin answers in its old v1 mode with an empty token. And every request names the tenant of
/// the computer: the app is single-tenant, so `organizations`/common fails with AADSTS50194.
const COMPAT: (&str, &str) = ("wam_compat", "2.0");

fn authority(tenant: &str) -> String {
    format!("https://login.microsoftonline.com/{tenant}")
}

/// A token and what the response said about it (for the test report; never the token itself).
struct Reply {
    token: String,
    /// `wamcompat_scopes`: the scopes the token was issued for.
    scopes: String,
    notes: Vec<String>,
}

fn init_thread() {
    // Multi-threaded apartment for this worker thread; "already initialised" is fine.
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
}

/// Requests a token silently, in the tenant `tenant`.
fn request(client_id: &str, scope: &str, tenant: &str) -> Result<Reply, String> {
    init_thread();
    let authority = authority(tenant);
    let extra = [COMPAT, ("authority", authority.as_str())];
    let provider = WebAuthenticationCoreManager::FindAccountProviderWithAuthorityAsync(
        &HSTRING::from(PROVIDER),
        &HSTRING::from(AUTHORITY),
    )
    .and_then(|op| op.join())
    .map_err(|e| format!("no Entra ID account provider: {e}"))?;
    let req = WebTokenRequest::Create(&provider, &HSTRING::from(scope), &HSTRING::from(client_id))
        .map_err(|e| format!("request: {e}"))?;
    let props = req.Properties().map_err(|e| format!("request: {e}"))?;
    for (key, value) in extra {
        props.Insert(&HSTRING::from(key), &HSTRING::from(value)).map_err(|e| format!("request: {e}"))?;
    }
    let result = WebAuthenticationCoreManager::GetTokenSilentlyAsync(&req)
        .and_then(|op| op.join())
        .map_err(|e| format!("silent request: {e}"))?;
    let status = result.ResponseStatus().map_err(|e| e.to_string())?;
    if status == WebTokenRequestStatus::Success {
        let data = result.ResponseData().map_err(|e| e.to_string())?;
        let first = data.GetAt(0).map_err(|e| e.to_string())?;
        let token = first.Token().map(|t| t.to_string_lossy()).map_err(|e| e.to_string())?;
        let mut notes = vec![format!("responses {}", data.Size().unwrap_or(0))];
        let mut scopes = String::new();
        // Names of the response properties and the length of each value; values may hold tokens.
        if let Ok(props) = first.Properties() {
            let mut names = Vec::new();
            if let Ok(it) = props.First() {
                while it.HasCurrent().unwrap_or(false) {
                    if let Ok(kv) = it.Current() {
                        let key = kv.Key().map(|k| k.to_string_lossy()).unwrap_or_default();
                        let len = kv.Value().map(|v| v.len()).unwrap_or(0);
                        if key == "wamcompat_scopes" {
                            scopes = kv.Value().map(|v| v.to_string_lossy()).unwrap_or_default();
                        }
                        names.push(format!("{key} ({len})"));
                    }
                    if !it.MoveNext().unwrap_or(false) {
                        break;
                    }
                }
            }
            names.sort();
            notes.push(format!("response properties: {}", names.join(", ")));
        }
        if let Ok(account) = first.WebAccount() {
            let provider = account.WebAccountProvider().and_then(|p| p.Id()).map(|i| i.to_string_lossy());
            notes.push(format!(
                "account: id {} chars, user {}, provider {}",
                account.Id().map(|i| i.len()).unwrap_or(0),
                account.UserName().map(|u| u.to_string_lossy()).unwrap_or_else(|_| "?".into()),
                provider.unwrap_or_else(|_| "?".into())
            ));
        }
        return Ok(Reply { token, scopes, notes });
    }
    let detail = result
        .ResponseError()
        .ok()
        .map(|e| {
            format!(
                "0x{:08X} {}",
                e.ErrorCode().unwrap_or(0),
                e.ErrorMessage().map(|m| m.to_string_lossy()).unwrap_or_default().trim()
            )
        })
        .unwrap_or_default();
    Err(format!("{} {detail}", status_name(status)))
}

fn status_name(s: WebTokenRequestStatus) -> &'static str {
    match s {
        WebTokenRequestStatus::UserCancel => "UserCancel",
        WebTokenRequestStatus::AccountSwitch => "AccountSwitch",
        WebTokenRequestStatus::UserInteractionRequired => "UserInteractionRequired",
        WebTokenRequestStatus::AccountProviderNotAvailable => "AccountProviderNotAvailable",
        WebTokenRequestStatus::ProviderError => "ProviderError",
        _ => "Success",
    }
}

/// The token for the server, or why there is none.
pub fn token(client_id: &str) -> Result<String, String> {
    let (_, _, tenant) = join_info().ok_or("not joined to Entra ID")?;
    if tenant.is_empty() {
        return Err("no tenant in the join information".into());
    }
    request(client_id, &scope(client_id), &tenant).map(|r| r.token)
}

/// One part of a JWT: base64url as specified, standard base64 tolerated; padding optional.
fn decode_part(part: &str) -> Result<Vec<u8>, String> {
    let part = part.trim_end_matches('=');
    URL_SAFE_NO_PAD.decode(part).or_else(|_| STANDARD_NO_PAD.decode(part)).map_err(|e| format!("base64: {e}"))
}

/// The JSON of one part of a token, or why it cannot be read.
fn json_part(token: &str, index: usize) -> Result<serde_json::Value, String> {
    let part = token.split('.').nth(index).ok_or_else(|| format!("no part {}", index + 1))?;
    serde_json::from_slice(&decode_part(part)?).map_err(|e| format!("JSON: {e}"))
}

/// Claims of a token, without checking anything (for the test report and expiry only).
pub fn claims(token: &str) -> Option<serde_json::Value> {
    json_part(token, 1).ok()
}

/// Shape of a token for the test report: lengths and header fields, never the token itself.
fn shape(token: &str) -> String {
    let parts: Vec<usize> = token.split('.').map(str::len).collect();
    let header = match json_part(token, 0) {
        Ok(h) => {
            let f = |k: &str| h.get(k).and_then(|v| v.as_str()).unwrap_or("–").to_string();
            format!("header alg {} typ {} enc {} kid {}", f("alg"), f("typ"), f("enc"), f("kid"))
        }
        Err(e) => format!("header unreadable ({e})"),
    };
    let payload = match json_part(token, 1) {
        Ok(_) => "payload readable".to_string(),
        Err(e) => format!("payload unreadable ({e})"),
    };
    format!("length {}, {} parts {:?}, {header}, {payload}", token.len(), parts.len(), parts)
}

/// Join state of the computer as Windows reports it: (join type, device ID, tenant ID).
/// Join type 1 = Entra-joined (or hybrid), 2 = registered (workplace join).
pub fn join_info() -> Option<(u32, String, String)> {
    unsafe {
        let mut info: *mut DSREG_JOIN_INFO = null_mut();
        if NetGetAadJoinInformation(std::ptr::null(), &mut info) != 0 {
            return None;
        }
        // A reference only when Windows filled the pointer in; nothing is read through a null one.
        let joined = info.as_ref()?;
        let read = |p: *mut u16| {
            if p.is_null() {
                return String::new();
            }
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
        };
        let out = (joined.joinType as u32, read(joined.pszDeviceId), read(joined.pszTenantId));
        NetFreeAadJoinInformation(info);
        Some(out)
    }
}

/// The checks of the server (`server/src/entra.rs`) without the signature, for the test report.
fn server_check(c: &serde_json::Value, client_id: &str, tenant: &str) -> Result<(), &'static str> {
    let s = |k: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
    let (client_id, tenant) = (client_id.to_ascii_lowercase(), tenant.to_ascii_lowercase());
    let iss = s("iss");
    if iss != format!("https://login.microsoftonline.com/{tenant}/v2.0")
        && iss != format!("https://sts.windows.net/{tenant}/")
    {
        return Err("issuer is not this tenant");
    }
    if s("tid") != tenant {
        return Err("other tenant");
    }
    if s("aud") != client_id && s("aud") != format!("api://{client_id}") {
        return Err("token is for another app");
    }
    if (if c.get("azp").is_some() { s("azp") } else { s("appid") }) != client_id {
        return Err("token was issued to another client");
    }
    if !s("scp").split(' ').any(|x| x == "notiflag.client") {
        return Err("scope notiflag.client missing");
    }
    if s("oid").len() != 36 {
        return Err("no oid");
    }
    Ok(())
}

/// `notiflag-client.exe --entra-test <client-id>`: what this session would send, for the admin.
/// The first line says whether the server would accept it. Lists claim names and identifying
/// values only, never the token itself.
pub fn test_report(client_id: &str) -> String {
    let Some((kind, device, tenant)) = join_info().filter(|(_, _, t)| !t.is_empty()) else {
        return "Result: NO – this computer is not joined to Entra ID (NetGetAadJoinInformation), \
                so the client sends no Entra identity."
            .into();
    };
    let join = format!("Join: type {kind}, device ID {device}, tenant {tenant}");
    let scope = scope(client_id);
    let (verdict, detail) = match request(client_id, &scope, &tenant) {
        Ok(reply) => {
            let c = claims(&reply.token).unwrap_or_default();
            let pick = |k: &str| c.get(k).map(|v| v.to_string()).unwrap_or_else(|| "–".into());
            let mut names: Vec<&String> = c.as_object().map(|o| o.keys().collect()).unwrap_or_default();
            names.sort();
            let verdict = match server_check(&c, client_id, &tenant) {
                Ok(()) => format!("Result: YES – the server would accept this token (user {})", pick("oid")),
                Err(why) => format!("Result: NO – the server would refuse this token: {why}"),
            };
            let detail = format!(
                "Token ({scope}, tenant authority, wam_compat 2.0):\n  ver {} aud {} iss {}\n  scp {} azp/appid {}/{} oid {}\n  wamcompat_scopes {}\n  claims: {}\n  token: {}\n  {}",
                pick("ver"),
                pick("aud"),
                pick("iss"),
                pick("scp"),
                pick("azp"),
                pick("appid"),
                pick("oid"),
                if reply.scopes.is_empty() { "–" } else { reply.scopes.as_str() },
                names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
                shape(&reply.token),
                reply.notes.join("\n  ")
            );
            (verdict, detail)
        }
        Err(e) => (format!("Result: NO – no token: {e}"), format!("Token ({scope}): failed")),
    };
    let mut out = vec![verdict, join, detail, "Comparison (not used by the client):".to_string()];
    let api = format!("api://{client_id}");
    for (name, scope) in [
        ("api://<client-id>/.default", format!("{api}/.default")),
        ("<client-id>/notiflag.client", format!("{client_id}/notiflag.client")),
        ("<client-id>/.default", format!("{client_id}/.default")),
    ] {
        let line = match request(client_id, &scope, &tenant) {
            Ok(reply) => {
                let c = claims(&reply.token).unwrap_or_default();
                match server_check(&c, client_id, &tenant) {
                    Ok(()) => "token, server would accept".to_string(),
                    Err(why) => format!("token, server would refuse: {why}"),
                }
            }
            // In full: AADSTS code, trace and correlation ID are what Microsoft support asks for.
            Err(e) => format!("failed: {e}"),
        };
        out.push(format!("  {name}: {line}"));
    }
    out.join("\n")
}

/// The session's token for one server, renewed before it expires. Failures are retried
/// after a while, so a computer without Entra ID costs one quick local call per half hour.
#[derive(Default)]
pub struct Identity {
    client_id: String,
    token: Option<String>,
    renew_at: Option<std::time::SystemTime>,
    last_error: Option<String>,
}

impl Identity {
    /// The token to send, if there is a valid one.
    pub fn current(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// Follows the server's announcement (`None`: the server does not use Entra ID).
    /// Returns a line for the log when something changed.
    pub fn update(&mut self, client_id: Option<&str>) -> Option<String> {
        use std::time::{Duration, SystemTime, UNIX_EPOCH};
        let Some(client_id) = client_id.filter(|c| !c.is_empty()) else {
            *self = Self::default();
            return None;
        };
        if client_id != self.client_id {
            *self = Self { client_id: client_id.to_string(), ..Self::default() };
        }
        let now = SystemTime::now();
        if self.renew_at.is_some_and(|at| now < at) {
            return None;
        }
        match token(client_id) {
            Ok(token) => {
                // Renew five minutes before expiry; WAM serves it from its cache until then.
                let exp = claims(&token).and_then(|c| c.get("exp").and_then(|v| v.as_u64())).unwrap_or(0);
                let renew = UNIX_EPOCH + Duration::from_secs(exp.saturating_sub(300));
                self.renew_at = Some(renew.max(now + Duration::from_secs(60)));
                let first = self.token.is_none();
                self.token = Some(token);
                self.last_error = None;
                first.then(|| "Entra ID identity obtained".to_string())
            }
            Err(e) => {
                self.token = None;
                self.renew_at = Some(now + Duration::from_secs(1800));
                let changed = self.last_error.as_deref() != Some(e.as_str());
                self.last_error = Some(e.clone());
                changed.then(|| format!("no Entra ID identity: {e}"))
            }
        }
    }
}
