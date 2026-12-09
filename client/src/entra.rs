//! Entra ID identity of the session, without a prompt.
//!
//! The Web Account Manager (WAM) of Windows hands out a token for the signed-in Entra account
//! (Entra-joined or hybrid-joined computer, primary refresh token). The server verifies its
//! signature; only then do `entra-*` recipients match. The token is kept in memory, never
//! written anywhere. Nothing is shown to the user: if a silent request fails, the client simply
//! runs without an Entra identity.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use std::ptr::null_mut;
use windows::{
    core::HSTRING,
    Security::Authentication::Web::Core::{WebAuthenticationCoreManager, WebTokenRequest, WebTokenRequestStatus},
};
use windows_sys::Win32::NetworkManagement::NetManagement::{
    NetFreeAadJoinInformation, NetGetAadJoinInformation, DSREG_JOIN_INFO,
};

const PROVIDER: &str = "https://login.microsoft.com";
const AUTHORITY: &str = "organizations";

/// How the token is requested: the scopes for the server's app registration.
pub fn scope(client_id: &str) -> String {
    format!("{client_id}/.default")
}

fn init_thread() {
    // Multi-threaded apartment for this worker thread; "already initialised" is fine.
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
}

/// Requests a token silently. `extra` are request properties such as `resource`.
fn request(client_id: &str, scope: &str, extra: &[(&str, &str)]) -> Result<String, String> {
    init_thread();
    let provider = WebAuthenticationCoreManager::FindAccountProviderWithAuthorityAsync(
        &HSTRING::from(PROVIDER),
        &HSTRING::from(AUTHORITY),
    )
    .and_then(|op| op.join())
    .map_err(|e| format!("no Entra ID account provider: {e}"))?;
    let req = WebTokenRequest::Create(&provider, &HSTRING::from(scope), &HSTRING::from(client_id))
        .map_err(|e| format!("request: {e}"))?;
    if !extra.is_empty() {
        let props = req.Properties().map_err(|e| format!("request: {e}"))?;
        for (key, value) in extra {
            props.Insert(&HSTRING::from(*key), &HSTRING::from(*value)).map_err(|e| format!("request: {e}"))?;
        }
    }
    let result = WebAuthenticationCoreManager::GetTokenSilentlyAsync(&req)
        .and_then(|op| op.join())
        .map_err(|e| format!("silent request: {e}"))?;
    let status = result.ResponseStatus().map_err(|e| e.to_string())?;
    if status == WebTokenRequestStatus::Success {
        let data = result.ResponseData().map_err(|e| e.to_string())?;
        let first = data.GetAt(0).map_err(|e| e.to_string())?;
        return first.Token().map(|t| t.to_string_lossy()).map_err(|e| e.to_string());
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
    request(client_id, &scope(client_id), &[])
}

/// Claims of a token, without checking anything (for the test report and expiry only).
pub fn claims(token: &str) -> Option<serde_json::Value> {
    let payload = token.split('.').nth(1)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?).ok()
}

/// Join state of the computer as Windows reports it: (join type, device ID, tenant ID).
/// Join type 1 = Entra-joined (or hybrid), 2 = registered (workplace join).
pub fn join_info() -> Option<(u32, String, String)> {
    unsafe {
        let mut info: *mut DSREG_JOIN_INFO = null_mut();
        if NetGetAadJoinInformation(std::ptr::null(), &mut info) != 0 || info.is_null() {
            return None;
        }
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
        let out = ((*info).joinType as u32, read((*info).pszDeviceId), read((*info).pszTenantId));
        NetFreeAadJoinInformation(info);
        Some(out)
    }
}

/// `notiflag-client.exe --entra-test <client-id>`: what this session would send, for the admin.
/// Lists claim names and the identifying values only, never the token itself.
pub fn test_report(client_id: &str) -> String {
    let mut out = Vec::new();
    match join_info() {
        Some((kind, device, tenant)) => out.push(format!("Join: type {kind}, device ID {device}, tenant {tenant}")),
        None => out.push("Join: not joined to Entra ID (NetGetAadJoinInformation)".into()),
    }
    let api = format!("api://{client_id}");
    type Variant<'a> = (&'a str, String, Vec<(&'a str, &'a str)>);
    let variants: [Variant; 5] = [
        ("A <client-id>/.default", scope(client_id), vec![]),
        ("B api://<client-id>/notiflag.client", format!("{api}/notiflag.client"), vec![]),
        ("C api://<client-id>/.default", format!("{api}/.default"), vec![]),
        ("D like A + openid profile", format!("{} openid profile", scope(client_id)), vec![]),
        ("E resource = api://<client-id> (v1)", String::new(), vec![("resource", api.as_str())]),
    ];
    for (name, scope, extra) in variants {
        match request(client_id, &scope, &extra) {
            Ok(token) => {
                let c = claims(&token).unwrap_or_default();
                let pick = |k: &str| c.get(k).map(|v| v.to_string()).unwrap_or_else(|| "–".into());
                let mut names: Vec<&String> = c.as_object().map(|o| o.keys().collect()).unwrap_or_default();
                names.sort();
                out.push(format!(
                    "{name}: OK\n  ver {} aud {} tid {} oid {} deviceid {} azp/appid {}/{}\n  claims: {}",
                    pick("ver"),
                    pick("aud"),
                    pick("tid"),
                    pick("oid"),
                    pick("deviceid"),
                    pick("azp"),
                    pick("appid"),
                    names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                ));
            }
            Err(e) => out.push(format!("{name}: failed: {e}")),
        }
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
