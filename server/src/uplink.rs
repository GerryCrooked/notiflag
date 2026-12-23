//! Connection to a service provider's hub (`HUB_URL` + `HUB_TOKEN`).
//!
//! The server keeps one outgoing HTTPS long-poll connection to the hub: it reports its
//! state (version, computers, titles of active messages, names of shared notification groups)
//! and takes over the hub's messages according to the `hub_messages` setting
//! (publish, hold for approval, or off). No inbound port is needed.
//!
//! Protocol: `POST {HUB_URL}/api/hub/sync?rev=<n>&wait=<s>` with `Authorization: Bearer
//! <HUB_TOKEN>` and a [`Report`] as JSON body. The hub answers `{rev, hub, messages}`,
//! holding the request until something changes when `rev` is current. See docs/HUB.md.

use crate::store::{self, now, Incident};
use crate::{admin, clean, refresh, Api, App};
use axum::{extract::State, http::HeaderMap, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use tracing::{info, warn};

/// Messages for customers carry this source on the customer instance.
pub const SOURCE: &str = "hub";
/// Desktops seen within this window count as active.
pub const ACTIVE_WINDOW: i64 = 30 * 86_400;

#[derive(Default)]
pub struct UplinkState {
    pub last_ok: Option<i64>,
    pub last_error: Option<String>,
    /// Hub messages (by the hub's id) to groups that are not shared with the provider.
    pub rejected: HashMap<String, Rejected>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rejected {
    pub at: i64,
    /// The groups as the hub named them.
    pub groups: Vec<String>,
    /// None of the addressed groups is shared, so the message is not shown at all.
    pub whole: bool,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct ReportIncident {
    pub title: String,
    pub severity: String,
    pub source: String,
    /// Only for silent alarms: the local id, so the hub can end the alarm (see `SyncReply::resolve`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Only for silent alarms: when it was raised.
    #[serde(skip_serializing_if = "is_zero")]
    pub created_at: i64,
    /// Only for silent alarms: nobody online would see it (the hub should step in).
    #[serde(skip_serializing_if = "is_false")]
    pub unseen: bool,
    /// Only for silent alarms: it went to the fallback recipients because none of the
    /// recipients was online.
    #[serde(skip_serializing_if = "is_false")]
    pub fallback: bool,
    /// Only for silent alarms: who takes care of it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub claimed_by: String,
    /// Only for silent alarms: a test alarm (drill).
    #[serde(skip_serializing_if = "is_false")]
    pub test: bool,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}
fn is_false(v: &bool) -> bool {
    !*v
}

/// What a customer instance tells the hub on every call.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Report {
    pub version: String,
    pub name: String,
    pub clients: i64,
    pub incidents: Vec<ReportIncident>,
    /// Names of the notification groups shared with the provider, so the hub can address them.
    /// Names of other groups never leave the server.
    pub teams: Vec<String>,
    /// Computers with the client, seen in the last 30 days (no user names).
    pub computers: Vec<ReportComputer>,
    /// How hub messages are taken over here: publish, approve or off.
    pub accepts: String,
    /// What happened here to the hub's messages, so the hub can show it per customer.
    pub states: Vec<ReportState>,
    /// Only when Entra ID recipients are on: whether the sync is current. Never members or names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entra: Option<ReportEntra>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct ReportEntra {
    pub last_sync: Option<i64>,
    pub stale: bool,
}

/// State of one hub message on the customer instance.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct ReportState {
    /// The hub's message id.
    pub id: String,
    /// pending (waiting for approval), shown, resolved, discarded or rejected (no group shared).
    pub state: String,
    /// Who approved, resolved or discarded it here (empty when nobody did).
    pub by: String,
    pub at: i64,
    /// Groups the hub addressed that are not shared (or do not exist; the hub is not told which).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rejected: Vec<String>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct ReportComputer {
    pub computer: String,
    pub version: String,
    pub last_seen: i64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct HubMessage {
    pub id: String,
    pub title: String,
    pub message: String,
    pub severity: String,
    pub status: String,
    /// Notification groups at the customer; empty means everyone there.
    pub teams: Vec<String>,
}

#[derive(Deserialize)]
struct SyncReply {
    rev: u64,
    #[serde(default)]
    hub: String,
    #[serde(default)]
    messages: Vec<HubMessage>,
    /// Ids of silent alarms here (from the report) that the provider has ended. Repeated until
    /// they are gone from the report; ids of anything else are ignored.
    #[serde(default)]
    resolve: Vec<String>,
}

pub async fn uplink_status(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let state = app.uplink.lock().unwrap();
    let hub = app.cfg.uplink.as_ref().map(|(url, _)| url.clone());
    Ok(Json(json!({
        "configured": hub.is_some(), "hub": hub,
        "last_ok": state.last_ok, "last_error": state.last_error, "now": now(),
    })))
}

/// The groups the provider may know about.
fn shared_names(teams: &[store::Team]) -> Vec<String> {
    teams.iter().filter(|t| t.shared).map(|t| t.name.clone()).collect()
}

/// Splits the groups a hub message is for into those shared with the provider and the rest.
/// Both empty means the hub addressed everyone here.
fn split_groups(addressed: &[String], teams: &[store::Team]) -> (Vec<String>, Vec<String>) {
    addressed
        .iter()
        .take(20)
        .map(|t| clean(t, 60))
        .partition(|name| teams.iter().any(|t| t.shared && t.name.eq_ignore_ascii_case(name.trim())))
}

fn report(app: &App) -> Report {
    let name = app.settings.read().unwrap().name.clone();
    let computers: Vec<ReportComputer> = { store::computers(&app.db.lock().unwrap(), now() - ACTIVE_WINDOW) }
        .unwrap_or_default()
        .into_iter()
        .map(|c| ReportComputer { computer: c.computer, version: c.version, last_seen: c.last_seen })
        .collect();
    let clients = computers.len() as i64;
    let live = app.live.read().unwrap().clone();
    let incidents = live
        .iter()
        .filter(|i| i.status == "active")
        .map(|i| ReportIncident {
            id: if i.source == crate::alarm::SOURCE { i.id.clone() } else { String::new() },
            created_at: if i.source == crate::alarm::SOURCE { i.created_at } else { 0 },
            unseen: i.alarm.as_ref().is_some_and(|a| a.unseen),
            fallback: i.alarm.as_ref().is_some_and(|a| a.fallback),
            claimed_by: i.alarm.as_ref().and_then(|a| a.claimed_by.clone()).unwrap_or_default(),
            test: i.alarm.as_ref().is_some_and(|a| a.test),
            title: i.title.clone(),
            severity: i.severity.clone(),
            source: match i.source.as_str() {
                "manual" | "webhook" | crate::alarm::SOURCE | SOURCE => i.source.clone(),
                _ => "monitoring".into(),
            },
        })
        .collect();
    let teams = shared_names(&app.teams.read().unwrap());
    let accepts = app.settings.read().unwrap().hub_messages.clone();
    let rejected = app.uplink.lock().unwrap().rejected.clone();
    let mut seen = HashSet::new();
    let local =
        { store::states_by_source(&app.db.lock().unwrap(), SOURCE) }.unwrap_or_default().into_iter().filter_map(|i| {
            let id = i.ext_key.clone()?;
            if !seen.insert(id.clone()) {
                return None; // only the newest local copy counts
            }
            let (state, by, at) = match i.status.as_str() {
                "draft" => ("pending", None, i.created_at),
                "active" => ("shown", i.approved_by.clone(), i.starts_at),
                "discarded" => ("discarded", i.resolved_by.clone(), i.resolved_at.unwrap_or(i.created_at)),
                _ => ("resolved", i.resolved_by.clone(), i.resolved_at.unwrap_or(i.created_at)),
            };
            let by = by.filter(|b| !b.starts_with("hub:")).unwrap_or_default();
            let rejected = rejected.get(&id).map(|r| r.groups.clone()).unwrap_or_default();
            Some(ReportState { id, state: state.into(), by, at, rejected })
        });
    let states = rejected
        .iter()
        .filter(|(_, r)| r.whole)
        .map(|(id, r)| ReportState {
            id: id.clone(),
            state: "rejected".into(),
            by: String::new(),
            at: r.at,
            rejected: r.groups.clone(),
        })
        .chain(local)
        .collect();
    let entra = app
        .cfg
        .entra
        .as_ref()
        .map(|_| ReportEntra { last_sync: app.entra.read().unwrap().last_sync, stale: crate::entra::stale(app) });
    Report { version: crate::VERSION.into(), name, clients, incidents, teams, computers, accepts, states, entra }
}

/// Ends the silent alarms the provider asked to end. Only alarms, whatever the setting for hub
/// messages: the provider may be the one who takes care of them. Returns how many were ended.
pub fn resolve_alarms(db: &rusqlite::Connection, actor: &str, ids: &[String]) -> Result<usize, rusqlite::Error> {
    let mut ended = 0;
    for id in ids.iter().take(100) {
        if let Some(i) = store::incident(db, id)? {
            if i.source == crate::alarm::SOURCE && i.status == "active" {
                ended += store::resolve_incident(db, &i.id, actor)?;
                info!(id = %i.id, by = %actor, "silent alarm ended by the service provider");
            }
        }
    }
    Ok(ended)
}

/// Mirrors the hub's messages into local incidents. Returns whether anything changed.
fn apply(app: &App, hub: &str, messages: &[HubMessage], resolve: &[String]) -> Result<bool, rusqlite::Error> {
    let actor = format!("hub:{}", clean(if hub.is_empty() { "service provider" } else { hub }, 70));
    let before = app.uplink.lock().unwrap().rejected.clone();
    let mut rejected = HashMap::new();
    let db = app.db.lock().unwrap();
    // Read under the lock, so that no message arrives for a name a group has just lost.
    let mode = app.settings.read().unwrap().hub_messages.clone();
    let teams = app.teams.read().unwrap().clone();
    let mut changed = resolve_alarms(&db, &actor, resolve)? > 0;
    let mut listed = HashSet::new();
    for m in messages.iter().take(100) {
        let id = clean(&m.id, 64);
        if id.is_empty() {
            continue;
        }
        listed.insert(id.clone());
        let active = m.status == "active";
        let known = store::latest_by_key(&db, SOURCE, &id)?;
        let (groups, refused) = match &known {
            // Decided when it arrived; sharing or unsharing a group later does not change it.
            // The hub keeps the name it used, also after the group got another one here.
            Some(local) => {
                let mut named = store::former_targets(&db, &local.id)?;
                named.extend(local.targets.iter().cloned());
                let here = |g: &String| named.iter().any(|t| t.eq_ignore_ascii_case(&format!("team:{g}")));
                let all = m.teams.iter().take(20).map(|t| clean(t, 60));
                all.partition(|g| local.targets.is_empty() || here(g))
            }
            None => split_groups(&m.teams, &teams),
        };
        // Without this check an empty list of recipients would mean everyone.
        let whole = known.is_none() && groups.is_empty() && !refused.is_empty();
        if !refused.is_empty() && (known.is_some() || (active && mode != "off")) {
            let at = before.get(&id).map_or_else(now, |r| r.at);
            rejected.insert(id.clone(), Rejected { at, groups: refused, whole });
        }
        if whole {
            if active && mode != "off" && !before.contains_key(&id) {
                info!(%id, "hub message not shown: none of its groups is shared with the service provider");
            }
            continue;
        }
        match known {
            None if active && mode != "off" => {
                let severity = if ["error", "warning", "info"].contains(&m.severity.as_str()) {
                    m.severity.clone()
                } else {
                    "error".into()
                };
                let t = now();
                store::insert_incident(
                    &db,
                    &Incident {
                        id: uuid::Uuid::new_v4().to_string(),
                        title: clean(&m.title, 120),
                        message: clean(&m.message, 1500),
                        severity,
                        targets: groups.iter().map(|g| format!("team:{g}")).collect(),
                        status: if mode == "approve" { "draft".into() } else { "active".into() },
                        source: SOURCE.into(),
                        ext_key: Some(id),
                        created_at: t,
                        starts_at: t,
                        ends_at: None,
                        resolved_at: None,
                        created_by: actor.clone(),
                        approved_by: None,
                        resolved_by: None,
                        alarm: None,
                    },
                )?;
                changed = true;
            }
            Some(local) if !active && local.status == "active" => {
                store::resolve_incident(&db, &local.id, &actor)?;
                changed = true;
            }
            Some(local) if !active && local.status == "draft" => {
                store::delete_incident(&db, &local.id)?;
                changed = true;
            }
            Some(local) if !active && local.status == "discarded" && local.ends_at.is_none() => {
                store::close_discarded(&db, &local.id)?;
                changed = true;
            }
            _ => {}
        }
    }
    // Gone from the hub entirely (deleted there, or the customer was renamed): close locally.
    for local in store::open_by_source(&db, SOURCE)? {
        if local.ext_key.as_ref().is_some_and(|key| !listed.contains(key)) {
            if local.status == "draft" {
                store::delete_incident(&db, &local.id)?;
            } else {
                store::resolve_incident(&db, &local.id, &actor)?;
            }
            changed = true;
        }
    }
    for local in store::discarded_open_by_source(&db, SOURCE)? {
        if local.ext_key.as_ref().is_some_and(|key| !listed.contains(key)) {
            store::close_discarded(&db, &local.id)?;
            changed = true;
        }
    }
    drop(db);
    app.uplink.lock().unwrap().rejected = rejected;
    Ok(changed)
}

pub async fn uplink_loop(app: App, url: String, token: String) {
    let endpoint = format!("{}/api/hub/sync", url.trim_end_matches('/'));
    let http = match reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .user_agent(format!("notiflag-server/{}", crate::VERSION))
        .build()
    {
        Ok(http) => http,
        Err(e) => {
            warn!("hub connection disabled: {e}");
            return;
        }
    };
    info!("connecting to hub {url}");
    let mut rev: Option<u64> = None;
    let mut failures: u64 = 0;
    loop {
        let mut request = http.post(&endpoint).bearer_auth(&token).json(&report(&app));
        if let Some(current) = rev {
            request = request.query(&[("rev", current.to_string()), ("wait", "25".to_string())]);
        }
        let exchange = async {
            match request.send().await.and_then(|r| r.error_for_status()) {
                Ok(response) => response.json::<SyncReply>().await.map_err(|e| e.to_string()),
                Err(e) => Err(match e.status() {
                    Some(StatusCode::UNAUTHORIZED) => {
                        "hub rejected the token (customer removed or token wrong)".to_string()
                    }
                    Some(status) => format!("hub answered {status}"),
                    None => e.without_url().to_string(),
                }),
            }
        };
        let result = tokio::select! {
            result = exchange => result,
            // Something the report covers changed here (e.g. a hub message was discarded):
            // drop the waiting long-poll and report again right away. The hub stores the
            // report before it waits, so nothing is lost.
            // Without `rev` the hub answers at once, so a group shared just now gets its messages.
            _ = app.uplink_wake.notified() => {
                rev = None;
                continue;
            }
        };
        match result {
            Ok(reply) => {
                if failures > 0 {
                    info!("hub connection restored");
                }
                failures = 0;
                rev = Some(reply.rev);
                match apply(&app, &reply.hub, &reply.messages, &reply.resolve) {
                    Ok(true) => refresh(&app),
                    Ok(false) => {}
                    Err(e) => warn!("applying hub messages failed: {e}"),
                }
                {
                    let mut state = app.uplink.lock().unwrap();
                    state.last_ok = Some(now());
                    state.last_error = None;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            Err(problem) => {
                failures += 1;
                if failures == 1 || failures.is_multiple_of(30) {
                    warn!("hub unreachable ({failures}x): {problem}");
                }
                app.uplink.lock().unwrap().last_error = Some(problem);
                rev = None;
                tokio::time::sleep(Duration::from_secs((failures * 5).min(60))).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn teams() -> Vec<store::Team> {
        [("Finance", true), ("Works council", false)]
            .map(|(name, shared)| store::Team { id: name.into(), name: name.into(), targets: vec![], shared })
            .to_vec()
    }
    fn split(addressed: &[&str]) -> (Vec<String>, Vec<String>) {
        split_groups(&addressed.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &teams())
    }

    #[test]
    fn only_shared_groups_are_reported() {
        assert_eq!(shared_names(&teams()), ["Finance"]);
    }

    /// Unknown and not shared look the same, and nothing turns into "everyone".
    #[test]
    fn groups_that_are_not_shared_are_refused() {
        assert_eq!(split(&["finance"]), (vec!["finance".into()], vec![]));
        assert_eq!(split(&["Works council"]), (vec![], vec!["Works council".into()]));
        assert_eq!(split(&["Nope"]), (vec![], vec!["Nope".into()]));
        assert_eq!(split(&["Finance", "Nope"]), (vec!["Finance".into()], vec!["Nope".into()]));
        assert_eq!(split(&[""]), (vec![], vec!["".into()]));
        assert_eq!(split(&[]), (vec![], vec![]));
    }
}
