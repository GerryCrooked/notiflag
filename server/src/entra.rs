//! Microsoft Entra ID recipients: `entra-group:<id>` and `entra-user:<id>`.
//!
//! Who sits at a desktop is not taken from the client's word: the client sends a token it got
//! from Windows for the signed-in Entra account (Web Account Manager, no prompt), and the server
//! checks its signature against the tenant's published keys. Only a checked identity matches
//! Entra recipients. Group memberships come from Microsoft Graph with the customer's own app
//! registration (read-only, certificate). Only groups used as recipients are read, again every
//! few minutes, and kept in the database so a message never waits for Graph: if Graph is
//! unreachable, the last known members are used and the web UI warns.
//!
//! There are no device groups: the token Windows issues to the client carries no device ID
//! (`deviceid` is a restricted claim, not available as an optional claim), and a device ID the
//! client merely reports would let any computer join any device group.

use crate::graph::{Credential, Graph};
use crate::store::now;
use crate::{admin, bad, env_bool, env_get, env_num, internal, store, Api, App, HttpError};
use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::signature;
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tracing::{debug, info, warn};

pub const KINDS: [&str; 2] = ["entra-group", "entra-user"];
/// Delegated scope of the app registration; only tokens for it are accepted from clients.
pub const CLIENT_SCOPE: &str = "notiflag.client";
/// Unused recipients keep their members this long, then they are deleted (data minimisation).
const KEEP_UNUSED: i64 = 24 * 3600;
/// Clients from this version on send an Entra identity.
pub const CLIENT_MIN: &str = "0.9.0";

/// Display names of the Entra recipients known here, for the recipient picker and lists.
pub fn names(conn: &Connection) -> rusqlite::Result<serde_json::Map<String, Value>> {
    let mut st = conn.prepare("SELECT target, name, members FROM entra_targets")?;
    let rows = st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, json!({"name": r.get::<_, String>(1)?, "members": r.get::<_, i64>(2)?})))
    })?;
    rows.collect()
}

/// Recipients that Entra ID said do not exist (any more) when they were read last.
pub fn gone(conn: &Connection) -> rusqlite::Result<HashSet<String>> {
    let mut st = conn.prepare("SELECT target FROM entra_targets WHERE error LIKE 'Graph answered 404%'")?;
    let rows = st.query_map([], |r| r.get(0))?;
    rows.collect()
}

#[derive(Debug)]
pub struct EntraConfig {
    pub tenant: String,
    pub client_id: String,
    pub sync_minutes: u64,
    pub login_url: String,
    pub graph_url: String,
    pub cert_path: String,
}

pub fn is_guid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            _ => c.is_ascii_hexdigit(),
        })
}

/// Reads `ENTRA_*`; `None` unless `ENTRA_ENABLED=yes`. Wrong values stop the start with a
/// clear message instead of running half configured.
pub fn load_config() -> Option<EntraConfig> {
    if !env_bool("ENTRA_ENABLED", false) {
        return None;
    }
    let cfg = EntraConfig {
        tenant: env_get("ENTRA_TENANT_ID", "").trim().to_ascii_lowercase(),
        client_id: env_get("ENTRA_CLIENT_ID", "").trim().to_ascii_lowercase(),
        sync_minutes: env_num("ENTRA_SYNC_MINUTES", 15u64).clamp(5, 1440),
        login_url: env_get("ENTRA_LOGIN_URL", "https://login.microsoftonline.com").trim_end_matches('/').to_string(),
        graph_url: env_get("ENTRA_GRAPH_URL", "https://graph.microsoft.com").trim_end_matches('/').to_string(),
        cert_path: cert_path(),
    };
    if !is_guid(&cfg.tenant) {
        stop("ENTRA_TENANT_ID must be the tenant ID (a GUID), not a domain name");
    }
    if !is_guid(&cfg.client_id) {
        stop("ENTRA_CLIENT_ID must be the Application (client) ID");
    }
    Some(cfg)
}

pub fn cert_path() -> String {
    env_get("ENTRA_CERT_PATH", "/run/secrets/entra.pem")
}

/// Stops the start over a configuration error: one clear line and exit code 1, no panic and no
/// backtrace (the container then restarts with the same message until the cause is fixed).
pub fn stop(message: &str) -> ! {
    // stderr, not tracing: this may happen before logging is set up.
    eprintln!("notiflag-server: {message}");
    std::process::exit(1)
}

/// Reads the server's key and certificate, or stops the start with a hint where to look.
pub fn credential_or_stop(variable: &str, path: &str) -> Credential {
    Credential::from_file(path).unwrap_or_else(|e| {
        let hint = if std::path::Path::new(path).exists() {
            "the file must hold the private key (BEGIN PRIVATE KEY) and the certificate, readable for uid 10001"
        } else {
            "is the key mounted? Check with: docker compose config | grep entra.pem (setup-entra.sh prints the mount line)"
        };
        stop(&format!("{variable} {e} – {hint}"))
    })
}

pub fn connect(cfg: &EntraConfig) -> Graph {
    let credential = credential_or_stop("ENTRA_CERT_PATH", &cfg.cert_path);
    Graph::new(&cfg.tenant, &cfg.client_id, credential, &cfg.login_url, &cfg.graph_url)
}

// ---- identity of a desktop ------------------------------------------------------------------

/// A checked Entra identity (lower case).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verified {
    pub oid: String,
}

fn b64(part: &str) -> Result<Vec<u8>, &'static str> {
    URL_SAFE_NO_PAD.decode(part.trim_end_matches('=')).map_err(|_| "not base64url")
}

/// Signing keys of the tenant: key ID -> (modulus, exponent).
pub type Keys = HashMap<String, (Vec<u8>, Vec<u8>)>;

pub fn parse_keys(jwks: &Value) -> Keys {
    let mut keys = Keys::new();
    for k in jwks.get("keys").and_then(Value::as_array).into_iter().flatten() {
        let s = |name: &str| k.get(name).and_then(Value::as_str).unwrap_or("");
        if s("kty") != "RSA" {
            continue;
        }
        if let (Ok(n), Ok(e)) = (b64(s("n")), b64(s("e"))) {
            keys.insert(s("kid").to_string(), (n, e));
        }
    }
    keys
}

/// Why a token is not accepted; `UnknownKey` asks for fresh keys.
#[derive(Debug, PartialEq)]
pub enum Rejected {
    UnknownKey,
    Invalid(&'static str),
}

/// Checks signature, issuer, audience, tenant, client, scope and lifetime.
pub fn verify(token: &str, keys: &Keys, cfg: &EntraConfig, at: i64) -> Result<(Verified, i64), Rejected> {
    use Rejected::Invalid;
    let parts: Vec<&str> = token.trim().split('.').collect();
    if parts.len() != 3 || token.len() > 16_000 {
        return Err(Invalid("not a JWT"));
    }
    let header: Value = serde_json::from_slice(&b64(parts[0]).map_err(Invalid)?).map_err(|_| Invalid("header"))?;
    if header.get("alg").and_then(Value::as_str) != Some("RS256") {
        return Err(Invalid("algorithm must be RS256"));
    }
    let kid = header.get("kid").and_then(Value::as_str).unwrap_or("");
    let (n, e) = keys.get(kid).ok_or(Rejected::UnknownKey)?;
    let sig = b64(parts[2]).map_err(Invalid)?;
    signature::RsaPublicKeyComponents { n, e }
        .verify(&signature::RSA_PKCS1_2048_8192_SHA256, format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig)
        .map_err(|_| Invalid("bad signature"))?;
    let c: Value = serde_json::from_slice(&b64(parts[1]).map_err(Invalid)?).map_err(|_| Invalid("claims"))?;
    let s = |name: &str| c.get(name).and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
    let tenant = &cfg.tenant;
    let iss = c.get("iss").and_then(Value::as_str).unwrap_or("");
    let issuers = [format!("{}/{tenant}/v2.0", cfg.login_url), format!("https://sts.windows.net/{tenant}/")];
    if !issuers.iter().any(|i| i.eq_ignore_ascii_case(iss)) {
        return Err(Invalid("issuer is not this tenant"));
    }
    if s("tid") != *tenant {
        return Err(Invalid("other tenant"));
    }
    let aud = s("aud");
    if aud != cfg.client_id && aud != format!("api://{}", cfg.client_id) {
        return Err(Invalid("token is for another app"));
    }
    // Issued to our own client (v2: azp, v1: appid), not to some other app calling our API.
    let client = if c.get("azp").is_some() { s("azp") } else { s("appid") };
    if client != cfg.client_id {
        return Err(Invalid("token was issued to another client"));
    }
    // A user's delegated token; app-only tokens carry roles instead of scp.
    if !s("scp").split(' ').any(|x| x == CLIENT_SCOPE) {
        return Err(Invalid("scope notiflag.client missing"));
    }
    let exp = c.get("exp").and_then(Value::as_i64).unwrap_or(0);
    let nbf = c.get("nbf").and_then(Value::as_i64).unwrap_or(0);
    if exp + 60 < at || nbf - 60 > at {
        return Err(Invalid("expired or not yet valid"));
    }
    let oid = s("oid");
    if !is_guid(&oid) {
        return Err(Invalid("no oid"));
    }
    Ok((Verified { oid }, exp))
}

#[derive(Default)]
pub struct Identities {
    keys: Keys,
    keys_fetched: i64,
    /// SHA-256 of a token -> identity and expiry, so each token is checked once.
    checked: HashMap<[u8; 32], (Verified, i64)>,
    rejected_logged: i64,
}

/// The identity behind `X-Notiflag-Identity`, or `None`. Never fails the request: a desktop
/// without a valid token still gets every message that is not addressed by Entra ID.
pub async fn identity(app: &App, token: Option<&str>) -> Option<Verified> {
    let cfg = app.cfg.entra.as_ref()?;
    let token = token?.trim();
    if token.is_empty() {
        return None;
    }
    let hash: [u8; 32] = Sha256::digest(token.as_bytes()).into();
    let t = now();
    let refresh = {
        let mut ids = app.identities.lock().unwrap();
        if let Some((v, exp)) = ids.checked.get(&hash) {
            if *exp + 60 >= t {
                return Some(v.clone());
            }
        }
        match verify(token, &ids.keys, cfg, t) {
            Ok((v, exp)) => {
                remember(&mut ids, hash, v.clone(), exp, t);
                return Some(v);
            }
            // Keys rotate: fetch them again, at most every five minutes.
            Err(Rejected::UnknownKey) => t - ids.keys_fetched > 300,
            Err(Rejected::Invalid(why)) => {
                log_rejected(&mut ids, why, t);
                return None;
            }
        }
    };
    if !refresh {
        return None;
    }
    let keys = fetch_keys(cfg).await;
    let mut ids = app.identities.lock().unwrap();
    ids.keys_fetched = t;
    match keys {
        Ok(keys) => ids.keys = keys,
        Err(e) => {
            warn!("Entra ID: signing keys not available: {e}");
            return None;
        }
    }
    match verify(token, &ids.keys, cfg, t) {
        Ok((v, exp)) => {
            remember(&mut ids, hash, v.clone(), exp, t);
            Some(v)
        }
        Err(Rejected::UnknownKey) => {
            log_rejected(&mut ids, "signed with an unknown key", t);
            None
        }
        Err(Rejected::Invalid(why)) => {
            log_rejected(&mut ids, why, t);
            None
        }
    }
}

fn remember(ids: &mut Identities, hash: [u8; 32], v: Verified, exp: i64, t: i64) {
    // Once per token (about hourly per desktop), so only at debug level: RUST_LOG=info,notiflag_core=debug
    debug!("Entra ID: identity accepted for {} until {exp}", v.oid);
    if ids.checked.len() > 20_000 {
        ids.checked.retain(|_, (_, e)| *e + 60 >= t);
    }
    ids.checked.insert(hash, (v, exp));
}

fn log_rejected(ids: &mut Identities, why: &str, t: i64) {
    // A misconfigured fleet would otherwise fill the log.
    if t - ids.rejected_logged > 600 {
        ids.rejected_logged = t;
        warn!("Entra ID: identity of a desktop not accepted: {why}");
    }
}

async fn fetch_keys(cfg: &EntraConfig) -> Result<Keys, String> {
    let url = format!("{}/{}/discovery/v2.0/keys", cfg.login_url, cfg.tenant);
    let client = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    let res = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("{url}: {status}"));
    }
    let keys = parse_keys(&res.json().await.map_err(|e| e.to_string())?);
    if keys.is_empty() {
        return Err(format!("{url}: no RSA keys"));
    }
    Ok(keys)
}

// ---- members of the recipients ----------------------------------------------------------------

/// Members per recipient: user object IDs.
#[derive(Default, Clone, Debug)]
pub struct Snapshot {
    pub members: HashMap<String, HashSet<String>>,
    pub last_sync: Option<i64>,
    pub last_error: Option<String>,
}

/// Does this Entra recipient include the desktop? `None` for other kinds.
pub fn matches(target: &str, who: Option<&Verified>, snap: &Snapshot) -> Option<bool> {
    let (kind, id) = target.split_once(':')?;
    if !KINDS.contains(&kind) {
        return None;
    }
    let Some(who) = who else { return Some(false) };
    let id = id.trim().to_ascii_lowercase();
    Some(match kind {
        "entra-user" => who.oid == id,
        _ => snap.members.get(&format!("entra-group:{id}")).is_some_and(|m| m.contains(&who.oid)),
    })
}

pub fn load(conn: &Connection) -> rusqlite::Result<Snapshot> {
    let mut snap = Snapshot::default();
    let mut st = conn.prepare("SELECT target, member FROM entra_members")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (target, member) = row?;
        snap.members.entry(target).or_default().insert(member);
    }
    snap.last_sync = store::kv_get(conn, "entra_last_sync")?.and_then(|v| v.parse().ok());
    Ok(snap)
}

fn save_members(
    conn: &mut Connection,
    target: &str,
    name: &str,
    members: &HashSet<String>,
    t: i64,
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM entra_members WHERE target=?1", [target])?;
    {
        let mut st = tx.prepare("INSERT INTO entra_members(target, member) VALUES (?1, ?2)")?;
        for m in members {
            st.execute(params![target, m])?;
        }
    }
    tx.execute(
        "UPDATE entra_targets SET name=?2, members=?3, synced_at=?4, error=NULL WHERE target=?1",
        params![target, name, members.len() as i64, t],
    )?;
    tx.commit()
}

/// Every Entra recipient in use: messages not yet resolved, notification groups, integrations,
/// rules and the silent alarm.
pub fn used(app: &App) -> Result<HashSet<String>, String> {
    Ok(recipients_in_use(app)?
        .into_iter()
        .filter_map(|t| {
            let (kind, id) = t.split_once(':')?;
            (KINDS.contains(&kind) && is_guid(id.trim())).then(|| format!("{kind}:{}", id.trim().to_ascii_lowercase()))
        })
        .collect())
}

/// Every recipient used anywhere: messages, notification groups, settings, rules, integrations.
pub fn recipients_in_use(app: &App) -> Result<Vec<String>, String> {
    let mut all: Vec<String> = Vec::new();
    for i in app.live.read().unwrap().iter() {
        all.extend(i.targets.iter().cloned());
        // Recipients an open alarm may still escalate to, even if its rule is gone.
        if let Some(plan) = i.alarm.as_ref().and_then(|a| a.plan.as_ref()) {
            all.extend(plan.fallback_targets.iter().cloned());
            all.extend(plan.escalation.iter().flat_map(|step| step.targets.iter().cloned()));
        }
    }
    for t in app.teams.read().unwrap().iter() {
        all.extend(t.targets.iter().cloned());
    }
    {
        let s = app.settings.read().unwrap();
        all.extend(s.alarm_targets.iter().cloned());
        all.extend(s.alarm_fallback_targets.iter().cloned());
        for step in &s.alarm_escalation {
            all.extend(step.targets.iter().cloned());
        }
        all.extend(s.offline_admin_recipients.iter().cloned());
    }
    for rule in app.alarm_rules.read().unwrap().iter() {
        all.extend(crate::alarm::rule_targets(rule).cloned());
    }
    for r in app.monitoring_rules.read().unwrap().iter() {
        all.extend(r.targets.iter().cloned());
    }
    {
        let db = app.db.lock().unwrap();
        for i in store::integrations(&db).map_err(|e| e.to_string())? {
            all.extend(i.targets);
        }
        // Read as well, so that their tiles can say how many desks they reach.
        all.extend(store::favourites(&db).map_err(|e| e.to_string())?);
        all.extend(crate::templates::targets(&db).map_err(|e| e.to_string())?);
    }
    Ok(all)
}

/// Reads one recipient from Graph: (display name, members).
async fn read(graph: &Graph, target: &str) -> Result<(String, HashSet<String>), String> {
    let (kind, id) = target.split_once(':').ok_or("bad target")?;
    const LIMIT: usize = 200_000;
    match kind {
        "entra-user" => {
            let u = graph.get(&format!("/v1.0/users/{id}?$select=id,displayName,userPrincipalName"), false).await?;
            let name = format!(
                "{} ({})",
                u.get("displayName").and_then(Value::as_str).unwrap_or(""),
                u.get("userPrincipalName").and_then(Value::as_str).unwrap_or("")
            );
            Ok((name, HashSet::from([id.to_string()])))
        }
        "entra-group" => {
            let g = graph.get(&format!("/v1.0/groups/{id}?$select=id,displayName"), false).await?;
            let name = g.get("displayName").and_then(Value::as_str).unwrap_or("").to_string();
            let path = format!("/v1.0/groups/{id}/transitiveMembers/microsoft.graph.user?$select=id&$top=999");
            let members = graph
                .list(&path, true, LIMIT)
                .await?
                .iter()
                .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_ascii_lowercase))
                .collect();
            Ok((name, members))
        }
        _ => Err("bad target".into()),
    }
}

/// One pass: forget long unused recipients, read the used ones. Errors keep the old members.
pub async fn sync_once(app: &App, graph: &Graph) -> Result<usize, String> {
    let used = used(app)?;
    let t = now();
    {
        let db = app.db.lock().unwrap();
        for target in &used {
            db.execute(
                "INSERT INTO entra_targets(target, last_used) VALUES (?1, ?2)
                 ON CONFLICT(target) DO UPDATE SET last_used=excluded.last_used",
                params![target, t],
            )
            .map_err(|e| e.to_string())?;
        }
        db.execute(
            "DELETE FROM entra_members WHERE target IN (SELECT target FROM entra_targets WHERE last_used < ?1)",
            [t - KEEP_UNUSED],
        )
        .map_err(|e| e.to_string())?;
        db.execute("DELETE FROM entra_targets WHERE last_used < ?1", [t - KEEP_UNUSED]).map_err(|e| e.to_string())?;
    }
    let mut failed = Vec::new();
    for target in &used {
        match read(graph, target).await {
            Ok((name, members)) => {
                save_members(&mut app.db.lock().unwrap(), target, &name, &members, t).map_err(|e| e.to_string())?;
                app.entra.write().unwrap().members.insert(target.clone(), members);
            }
            Err(e) => {
                let _ = app
                    .db
                    .lock()
                    .unwrap()
                    .execute("UPDATE entra_targets SET error=?2 WHERE target=?1", params![target, e]);
                failed.push(format!("{target}: {e}"));
            }
        }
    }
    // Drop members of forgotten recipients from memory as well.
    let kept: HashSet<String> = {
        let db = app.db.lock().unwrap();
        let mut st = db.prepare("SELECT target FROM entra_targets").map_err(|e| e.to_string())?;
        let rows = st.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?;
        rows.filter_map(Result::ok).collect()
    };
    app.entra.write().unwrap().members.retain(|k, _| kept.contains(k));
    if failed.is_empty() {
        store::kv_set(&app.db.lock().unwrap(), "entra_last_sync", &t.to_string()).map_err(|e| e.to_string())?;
        let mut snap = app.entra.write().unwrap();
        snap.last_sync = Some(t);
        snap.last_error = None;
        Ok(used.len())
    } else {
        let e = failed.join("; ");
        app.entra.write().unwrap().last_error = Some(e.clone());
        Err(e)
    }
}

pub async fn sync_loop(app: App, graph: std::sync::Arc<Graph>) {
    let every = Duration::from_secs(app.cfg.entra.as_ref().map(|c| c.sync_minutes).unwrap_or(15) * 60);
    loop {
        match sync_once(&app, &graph).await {
            Ok(n) => info!("Entra ID synced: {n} recipients"),
            Err(e) => warn!("Entra ID sync: {e}"),
        }
        // A newly chosen group is read right away instead of at the next interval.
        let _ = tokio::time::timeout(every, app.entra_wake.notified()).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

/// Graph is out of date when the last complete sync is older than three intervals.
pub fn stale(app: &App) -> bool {
    let Some(cfg) = app.cfg.entra.as_ref() else { return false };
    let last = app.entra.read().unwrap().last_sync;
    last.is_none_or(|t| now() - t > 3 * 60 * cfg.sync_minutes as i64)
}

// ---- admin endpoints ---------------------------------------------------------------------------

fn graph(app: &App) -> Result<&Graph, HttpError> {
    app.graph.as_deref().ok_or_else(|| bad("err_entra_off"))
}

/// GET /api/admin/entra: configuration, sync state and the recipients in use.
pub async fn status(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let Some(cfg) = app.cfg.entra.as_ref() else { return Ok(Json(json!({"enabled": false}))) };
    let targets: Vec<Value> = {
        let db = app.db.lock().unwrap();
        let mut st = db
            .prepare("SELECT target, name, members, synced_at, error FROM entra_targets ORDER BY name COLLATE NOCASE")
            .map_err(internal)?;
        let rows = st
            .query_map([], |r| {
                Ok(json!({"target": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "members": r.get::<_, i64>(2)?,
                          "synced_at": r.get::<_, Option<i64>>(3)?, "error": r.get::<_, Option<String>>(4)?}))
            })
            .map_err(internal)?;
        rows.collect::<Result<_, _>>().map_err(internal)?
    };
    let snap = app.entra.read().unwrap().clone();
    Ok(Json(json!({
        "enabled": true, "tenant": cfg.tenant, "client_id": cfg.client_id,
        "consent_url": format!("{}/{}/adminconsent?client_id={}", cfg.login_url, cfg.tenant, cfg.client_id),
        "sync_minutes": cfg.sync_minutes, "last_sync": snap.last_sync, "last_error": snap.last_error,
        "stale": stale(&app), "targets": targets,
        "certificate": app.graph.as_ref().is_some_and(|g| g.uses_certificate()),
    })))
}

/// POST /api/admin/entra/test: signs in and tries each permission once.
pub async fn test(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let graph = graph(&app)?;
    if let Err(e) = graph.token().await {
        return Ok(Json(json!({"ok": false, "sign_in": e})));
    }
    let mut checks = Vec::new();
    let mut ok = true;
    for (permission, path) in
        [("GroupMember.Read.All", "/v1.0/groups?$top=1&$select=id"), ("User.Read.All", "/v1.0/users?$top=1&$select=id")]
    {
        let result = graph.get(path, false).await;
        ok &= result.is_ok();
        checks.push(json!({"permission": permission, "ok": result.is_ok(), "error": result.err()}));
    }
    app.entra_wake.notify_one();
    Ok(Json(json!({"ok": ok, "sign_in": null, "checks": checks})))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    kind: String,
    q: String,
}

#[derive(Deserialize)]
pub struct MembersQuery {
    target: String,
}

/// GET /api/admin/entra/members?target=entra-group:<id>: whom a recipient reaches, to find out
/// why somebody does not get a message. Names are read from Graph for this answer only and never
/// stored; `computers` are the desktops that proved this account at their last contact.
pub async fn members(State(app): State<App>, headers: HeaderMap, Query(q): Query<MembersQuery>) -> Api {
    admin(&app, &headers)?;
    let graph = graph(&app)?;
    let (kind, id) = q.target.split_once(':').ok_or_else(|| bad("err_target_format"))?;
    let id = id.trim().to_ascii_lowercase();
    if !KINDS.contains(&kind) {
        return Err(bad("err_target_kind"));
    }
    if !is_guid(&id) {
        return Err(bad("err_target_value"));
    }
    const FIELDS: &str = "$select=id,displayName,userPrincipalName";
    let gateway = |e: String| (axum::http::StatusCode::BAD_GATEWAY, e);
    // The first 999 are enough to look somebody up; `more` says that there are others.
    let (users, more) = if kind == "entra-user" {
        (vec![graph.get(&format!("/v1.0/users/{id}?{FIELDS}"), false).await.map_err(gateway)?], false)
    } else {
        let path = format!("/v1.0/groups/{id}/transitiveMembers/microsoft.graph.user?{FIELDS}&$top=999");
        let page = graph.get(&path, true).await.map_err(gateway)?;
        let users = page.get("value").and_then(Value::as_array).cloned().unwrap_or_default();
        (users, page.get("@odata.nextLink").is_some())
    };
    let seen = store::computers(&app.db.lock().unwrap(), now() - crate::uplink::ACTIVE_WINDOW).map_err(internal)?;
    let mut computers: HashMap<String, Vec<String>> = HashMap::new();
    for c in seen.into_iter().filter(|c| c.entra) {
        computers.entry(c.entra_oid).or_default().push(c.computer.to_uppercase());
    }
    let mut list: Vec<Value> = users
        .iter()
        .map(|u| {
            let s = |k: &str| u.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let oid = s("id").to_ascii_lowercase();
            let at = computers.get(&oid).cloned().unwrap_or_default();
            json!({"id": oid, "name": s("displayName"), "upn": s("userPrincipalName"), "computers": at})
        })
        .collect();
    list.sort_by_key(|u| u["name"].as_str().unwrap_or("").to_lowercase());
    Ok(Json(json!({"target": format!("{kind}:{id}"), "members": list, "more": more})))
}

/// Percent-encodes a query value.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Search text for Graph's $search: quotes and backslashes would break out of the phrase.
pub fn search_text(q: &str) -> String {
    q.chars().filter(|c| !matches!(c, '"' | '\\') && !c.is_control()).take(60).collect::<String>().trim().to_string()
}

/// GET /api/admin/entra/search?kind=group|user&q=…: candidates for the recipient picker.
pub async fn search(State(app): State<App>, headers: HeaderMap, Query(q): Query<SearchQuery>) -> Api {
    admin(&app, &headers)?;
    let graph = graph(&app)?;
    let text = search_text(&q.q);
    if text.chars().count() < 2 {
        return Ok(Json(json!({"results": []})));
    }
    let path = match q.kind.as_str() {
        "group" => format!(
            "/v1.0/groups?$search={}&$select=id,displayName,description&$top=25&$orderby=displayName",
            encode(&format!("\"displayName:{text}\""))
        ),
        "user" => format!(
            "/v1.0/users?$search={}&$select=id,displayName,userPrincipalName&$top=25&$orderby=displayName",
            encode(&format!("\"displayName:{text}\" OR \"userPrincipalName:{text}\""))
        ),
        _ => return Err(bad("err_target_kind")),
    };
    let body = graph.get(&path, true).await.map_err(|e| (axum::http::StatusCode::BAD_GATEWAY, e))?;
    let results: Vec<Value> = body
        .get("value")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|o| {
            let s = |k: &str| o.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            json!({"id": s("id"), "name": s("displayName"), "detail": if q.kind == "user" { s("userPrincipalName") } else { s("description") }})
        })
        .collect();
    Ok(Json(json!({"results": results})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{tests::test_pem, Credential};

    const TENANT: &str = "11111111-2222-3333-4444-555555555555";
    const CLIENT: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    const OID: &str = "99999999-8888-7777-6666-555555555555";

    fn cfg() -> EntraConfig {
        EntraConfig {
            tenant: TENANT.into(),
            client_id: CLIENT.into(),
            sync_minutes: 15,
            login_url: "https://login.microsoftonline.com".into(),
            graph_url: "https://graph.microsoft.com".into(),
            cert_path: String::new(),
        }
    }

    /// Signs claims with the test key, as Entra would; returns token and the matching keys.
    fn sign(claims: Value, kid: &str) -> (String, Keys) {
        let Credential::Certificate { key, .. } = Credential::from_pem(&test_pem()).unwrap() else { panic!() };
        let header = json!({"alg": "RS256", "typ": "JWT", "kid": kid});
        let input =
            format!("{}.{}", URL_SAFE_NO_PAD.encode(header.to_string()), URL_SAFE_NO_PAD.encode(claims.to_string()));
        let mut sig = vec![0; key.public().modulus_len()];
        key.sign(&signature::RSA_PKCS1_SHA256, &ring::rand::SystemRandom::new(), input.as_bytes(), &mut sig).unwrap();
        let (n, e) = rsa_public(key.public().as_ref());
        let keys = Keys::from([("k1".to_string(), (n, e))]);
        (format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig)), keys)
    }

    /// Modulus and exponent from a DER RSAPublicKey (SEQUENCE { INTEGER n, INTEGER e }).
    fn rsa_public(der: &[u8]) -> (Vec<u8>, Vec<u8>) {
        fn item(d: &[u8]) -> (&[u8], &[u8]) {
            let (len, skip) = match d[1] {
                l if l < 0x80 => (l as usize, 2),
                l => {
                    let n = (l & 0x7f) as usize;
                    (d[2..2 + n].iter().fold(0usize, |a, b| a << 8 | *b as usize), 2 + n)
                }
            };
            (&d[skip..skip + len], &d[skip + len..])
        }
        let (seq, _) = item(der);
        let (n, rest) = item(seq);
        let (e, _) = item(rest);
        let strip = |x: &[u8]| x.iter().skip_while(|b| **b == 0).copied().collect::<Vec<u8>>();
        (strip(n), strip(e))
    }

    fn good() -> Value {
        json!({"iss": format!("https://login.microsoftonline.com/{TENANT}/v2.0"), "tid": TENANT, "aud": CLIENT,
               "azp": CLIENT, "scp": "notiflag.client", "oid": OID,
               "nbf": 1000, "exp": 5000, "ver": "2.0"})
    }

    #[test]
    fn a_valid_token_gives_the_user() {
        let (token, keys) = sign(good(), "k1");
        let (v, exp) = verify(&token, &keys, &cfg(), 2000).unwrap();
        assert_eq!(v.oid, OID);
        assert_eq!(exp, 5000);
    }

    #[test]
    fn everything_that_must_match_is_checked() {
        let cases: [(&str, Value); 8] = [
            ("iss", json!("https://login.microsoftonline.com/00000000-0000-0000-0000-000000000000/v2.0")),
            ("tid", json!("00000000-0000-0000-0000-000000000000")),
            ("aud", json!("00000003-0000-0000-c000-000000000000")),
            ("azp", json!("00000000-0000-0000-0000-000000000001")),
            ("scp", json!("User.Read")),
            ("exp", json!(1500)),
            ("nbf", json!(4000)),
            ("oid", json!("")),
        ];
        for (claim, value) in cases {
            let mut c = good();
            c[claim] = value;
            let (token, keys) = sign(c, "k1");
            assert!(matches!(verify(&token, &keys, &cfg(), 2000), Err(Rejected::Invalid(_))), "{claim} not checked");
        }
        // App-only token: roles, no scp.
        let mut c = good();
        c.as_object_mut().unwrap().remove("scp");
        c["roles"] = json!(["notiflag.client"]);
        let (token, keys) = sign(c, "k1");
        assert!(verify(&token, &keys, &cfg(), 2000).is_err());
    }

    #[test]
    fn signature_and_key_are_checked() {
        let (token, keys) = sign(good(), "k1");
        let mut parts: Vec<String> = token.split('.').map(str::to_string).collect();
        let mut c = good();
        c["oid"] = json!("12345678-1234-1234-1234-123456789012");
        parts[1] = URL_SAFE_NO_PAD.encode(c.to_string());
        assert_eq!(verify(&parts.join("."), &keys, &cfg(), 2000), Err(Rejected::Invalid("bad signature")));
        let (other, _) = sign(good(), "k2");
        assert_eq!(verify(&other, &keys, &cfg(), 2000), Err(Rejected::UnknownKey));
        // "none" or HMAC tokens are refused before any key is looked at.
        let none =
            format!("{}.{}.", URL_SAFE_NO_PAD.encode(r#"{"alg":"none"}"#), URL_SAFE_NO_PAD.encode(good().to_string()));
        assert!(matches!(verify(&none, &keys, &cfg(), 2000), Err(Rejected::Invalid(_))));
    }

    /// The claims a WAM token of an Entra-joined Windows 11 had in the test (10.12.2026), with
    /// tenant authority and wam_compat 2.0: no deviceid. With scp User.Read, as `.default` for
    /// the app itself gave, it is refused; with notiflag.client it gives the user.
    #[test]
    fn a_wam_token_as_seen_in_the_field() {
        let mut c = json!({"aio": "x", "aud": CLIENT, "azp": CLIENT, "azpacr": "0", "exp": 5000, "iat": 1000,
            "iss": format!("https://login.microsoftonline.com/{TENANT}/v2.0"), "name": "Test", "nbf": 1000,
            "oid": OID, "preferred_username": "test@example.com", "rh": "x", "scp": "User.Read", "sid": "x",
            "sub": "x", "tid": TENANT, "uti": "x", "ver": "2.0", "xms_ftd": "x"});
        let (token, keys) = sign(c.clone(), "k1");
        assert_eq!(verify(&token, &keys, &cfg(), 2000), Err(Rejected::Invalid("scope notiflag.client missing")));
        c["scp"] = json!("notiflag.client");
        let (token, keys) = sign(c, "k1");
        let (v, _) = verify(&token, &keys, &cfg(), 2000).unwrap();
        assert_eq!(v.oid, OID);
    }

    #[test]
    fn v1_tokens_with_api_uri_are_accepted() {
        let mut c = good();
        c["iss"] = json!(format!("https://sts.windows.net/{TENANT}/"));
        c["aud"] = json!(format!("api://{CLIENT}"));
        c.as_object_mut().unwrap().remove("azp");
        c["appid"] = json!(CLIENT);
        let (token, keys) = sign(c, "k1");
        assert!(verify(&token, &keys, &cfg(), 2000).is_ok());
    }

    #[test]
    fn recipients_match_only_checked_identities() {
        let g = "12345678-0000-0000-0000-00000000000a";
        let mut snap = Snapshot::default();
        snap.members.insert(format!("entra-group:{g}"), HashSet::from([OID.to_string()]));
        let me = Verified { oid: OID.into() };
        assert_eq!(matches(&format!("entra-group:{}", g.to_uppercase()), Some(&me), &snap), Some(true));
        assert_eq!(matches(&format!("entra-user:{OID}"), Some(&me), &snap), Some(true));
        assert_eq!(matches(&format!("entra-group:{g}"), None, &snap), Some(false));
        // Device groups are no recipient kind (the token carries no device ID).
        assert_eq!(matches("entra-device-group:12345678-0000-0000-0000-00000000000b", Some(&me), &snap), None);
        assert_eq!(matches("host:PC-*", Some(&me), &snap), None);
    }

    /// A small stand-in for login.microsoftonline.com and Graph: paging, one 429, casts.
    async fn mock_graph() -> String {
        use axum::{
            extract::Path,
            http::StatusCode,
            response::IntoResponse,
            routing::{get, post},
            Router,
        };
        use std::sync::atomic::{AtomicBool, Ordering};
        static THROTTLED: AtomicBool = AtomicBool::new(false);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let next = format!("{base}/v1.0/page2");
        let app = Router::new()
            .route(
                "/{tenant}/oauth2/v2.0/token",
                post(|| async { axum::Json(json!({"access_token": "t", "expires_in": 3600})) }),
            )
            .route(
                "/v1.0/groups/{id}",
                get(|Path(id): Path<String>| async move { axum::Json(json!({"id": id, "displayName": "Sales"})) }),
            )
            .route(
                "/v1.0/groups/{id}/transitiveMembers/{cast}",
                get(move |Path((_, _cast)): Path<(String, String)>| {
                    let next = next.clone();
                    async move {
                        if !THROTTLED.swap(true, Ordering::SeqCst) {
                            return (StatusCode::TOO_MANY_REQUESTS, [("retry-after", "1")], "slow down")
                                .into_response();
                        }
                        axum::Json(json!({"value": [{"id": "U1"}, {"id": "u2"}], "@odata.nextLink": next}))
                            .into_response()
                    }
                }),
            )
            .route("/v1.0/page2", get(|| async { axum::Json(json!({"value": [{"id": "u3"}]})) }));
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        base
    }

    #[tokio::test]
    async fn members_are_read_across_pages_after_throttling() {
        let base = mock_graph().await;
        let graph = Graph::new(TENANT, CLIENT, Credential::Secret("s".into()), &base, &base);
        let g = "12345678-0000-0000-0000-00000000000a";
        let (name, members) = read(&graph, &format!("entra-group:{g}")).await.unwrap();
        assert_eq!(name, "Sales");
        let mut m: Vec<_> = members.into_iter().collect();
        m.sort();
        assert_eq!(m, ["u1", "u2", "u3"]);
        // A nextLink to another host is never followed (the token would go there).
        assert!(graph.get("https://evil.example/v1.0/x", false).await.is_err());
    }

    #[test]
    fn search_text_cannot_break_out() {
        assert_eq!(search_text(r#"Sales" OR "x\"#), "Sales OR x");
        assert_eq!(encode("a b\"c"), "a%20b%22c");
        assert!(is_guid("12345678-1234-1234-1234-123456789abc"));
        assert!(!is_guid("12345678-1234-1234-1234-123456789abg"));
        assert!(!is_guid("contoso.onmicrosoft.com"));
    }
}
