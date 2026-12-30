//! Update notice: asks GitHub every few hours for the newest release of Notiflag and tells
//! signed-in admins when it is newer than this server. Nothing is installed automatically.
//!
//! Only GitHub is contacted, with a plain GET of the public release list: no key, no version,
//! no id of this installation. GitHub sees the server's address, as with any download.
//! Off with `UPDATE_CHECK=no`; also off for add-ons such as the hub, which have their own releases.

use crate::store::now;
use crate::{admin, Api, App};
use axum::{extract::State, http::HeaderMap, Json};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use tracing::{info, warn};

/// The public list of releases. `latest` never names a draft or a pre-release.
const LATEST: &str = "https://api.github.com/repos/GerryCrooked/notiflag/releases/latest";
/// Release pages may only point here (the link is shown to admins).
const RELEASES: &str = "https://github.com/GerryCrooked/notiflag/releases/tag/";

#[derive(Default)]
pub struct UpdateState {
    /// Newest release found: version without the leading `v`, and its page.
    pub latest: Option<(String, String)>,
    pub checked_at: Option<i64>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// `1.2.3` as numbers; anything else (pre-releases, text) is not a version here.
pub fn parse(v: &str) -> Option<[u64; 3]> {
    let mut parts = v.trim().trim_start_matches('v').split('.');
    let mut out = [0u64; 3];
    for slot in &mut out {
        let p = parts.next()?;
        if p.is_empty() || p.len() > 9 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *slot = p.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}

/// Whether `candidate` is a newer version than `current`. `current` may carry a suffix: the final
/// release follows its own candidates (`0.11.0-rc.1`), but not a build from the source after it
/// (`-edge`, `-dev`), which carries the number of the last release and is that release or newer.
pub fn newer(candidate: &str, current: &str) -> bool {
    let (base, suffix) = current.split_once('-').unwrap_or((current, ""));
    let before = ["rc", "alpha", "beta"].iter().any(|p| suffix.starts_with(p));
    match (parse(candidate), parse(base)) {
        (Some(a), Some(b)) => a > b || (a == b && before),
        _ => false,
    }
}

/// The release from GitHub's answer, if it is a usable final release.
fn release(body: &str) -> Option<(String, String)> {
    let r: Release = serde_json::from_str(body).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    let version = parse(&r.tag_name)?;
    let version = format!("{}.{}.{}", version[0], version[1], version[2]);
    // Built here rather than taken from the answer, so the link can only lead to this repository.
    let url = format!("{RELEASES}v{version}");
    Some((version, url))
}

pub async fn update_loop(app: App, hours: u64) {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        // GitHub requires a user agent; this one says nothing about the installation.
        .user_agent("notiflag-update-check")
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            warn!("update check disabled: {e}");
            return;
        }
    };
    tokio::time::sleep(Duration::from_secs(60)).await;
    let mut failures = 0u32;
    loop {
        let found = async {
            let response = client
                .get(LATEST)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|e| e.without_url().to_string())?;
            let body = response.text().await.map_err(|e| e.to_string())?;
            Ok::<_, String>(release(&body))
        }
        .await;
        match found {
            Ok(latest) => {
                failures = 0;
                if let Some((version, _)) = latest.as_ref().filter(|(v, _)| newer(v, crate::VERSION)) {
                    info!("Notiflag {version} is available (this server: {})", crate::VERSION);
                }
                let mut state = app.update.lock().unwrap();
                state.latest = latest;
                state.checked_at = Some(now());
            }
            Err(problem) => {
                failures += 1;
                // Quiet: servers without internet access are normal. Once, then every few days.
                if failures == 1 || failures.is_multiple_of(20) {
                    warn!("update check failed ({failures}x): {problem} (set UPDATE_CHECK=no to switch it off)");
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(hours * 3600)).await;
    }
}

/// For signed-in admins only: whether a newer release exists.
pub async fn update_status(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let current = crate::VERSION;
    let state = app.update.lock().unwrap();
    let available = state.latest.as_ref().filter(|(v, _)| newer(v, current));
    Ok(Json(json!({
        "enabled": app.update_check_enabled(),
        "current": current,
        "available": available.map(|(v, _)| v),
        "release_url": available.map(|(_, u)| u),
        "checked_at": state.checked_at,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("v0.8.1", "0.8.0"));
        assert!(!newer("0.8.0", "0.8.0"));
        assert!(!newer("0.7.9", "0.8.0"));
        assert!(!newer("0.9.0-rc.1", "0.8.0"), "pre-releases are not offered");
        assert!(!newer("0.9", "0.8.0"));
        assert!(!newer("0.9.0.1", "0.8.0"));
        assert!(!newer("", "0.8.0"));
        assert!(newer("0.11.0", "0.11.0-rc.1"), "the release follows its candidate");
        assert!(!newer("0.11.0", "0.11.0-dev") && !newer("0.11.0", "0.11.0-edge"), "built after that release");
        assert!(newer("0.11.1", "0.11.0-dev") && newer("0.12.0", "0.11.0-edge"));
        assert!(!newer("0.10.1", "0.11.0-rc.1") && !newer("0.11.0", "0.11.1-rc.1"));
    }

    #[test]
    fn only_final_releases_with_a_link_to_this_repository() {
        let r = release(r#"{"tag_name":"v0.9.0","html_url":"https://evil.example/","draft":false,"prerelease":false}"#);
        assert_eq!(r, Some(("0.9.0".into(), "https://github.com/GerryCrooked/notiflag/releases/tag/v0.9.0".into())));
        assert_eq!(release(r#"{"tag_name":"v0.9.0","prerelease":true}"#), None);
        assert_eq!(release(r#"{"tag_name":"v0.9.0","draft":true}"#), None);
        assert_eq!(release(r#"{"tag_name":"v0.9.0\"><script>"}"#), None);
        assert_eq!(release("not json"), None);
    }
}
