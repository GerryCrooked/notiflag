//! Notiflag server: incidents in SQLite, long-poll delivery to desktop clients,
//! monitoring webhooks with auto-resolve, and a small admin web UI.
//!
//! Built as a library so that add-ons can run the same server with an [`Extension`]
//! (extra routes, recipient kinds, tables and an admin UI script). The plain server
//! binary is `src/main.rs`.

mod ad;
mod ai_template;
pub mod alarm;
mod backup;
mod edit;
mod entra;
mod favourites;
pub mod glob;
mod graph;
mod hooks;
pub mod i18n;
pub(crate) mod inbound;
pub mod license;
mod m365;
mod mst;
mod overdue;
mod probe;
mod reach;
pub mod rulesets;
mod shadow;
pub mod sound;
pub mod store;
mod suggest;
mod templates;
mod tree;
mod update;
mod uplink;
mod zip;

use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    env,
    net::SocketAddr,
    sync::{Arc, Mutex, RwLock},
    time::Duration,
};
use store::{now, Incident, Integration, Settings};
use subtle::ConstantTimeEq;
use tokio::sync::{watch, Notify};
use tracing::{error, info, warn};

// Re-exported so add-ons compile against exactly the same versions.
pub use axum;
pub use rusqlite;
pub use serde_json;
pub use tokio;
pub use tracing;
pub use uuid;

pub type HttpError = (StatusCode, String);
pub type Api = Result<Json<Value>, HttpError>;

struct Config {
    admin_token: String,
    client_token: String,
    session_hours: i64,
    retention_days: i64,
    locales_dir: String,
    client_msi: String,
    ad: Option<ad::AdConfig>,
    /// This server reports to a hub: (url, token).
    uplink: Option<(String, String)>,
    /// `LICENSE_KEY` and the portal to check it with.
    license: Option<license::LicenseConfig>,
    /// Microsoft 365 service health (`M365_TENANT_ID` …).
    m365: Option<m365::M365Config>,
    /// Ask GitHub for new releases every this many hours (`UPDATE_CHECK`, `UPDATE_CHECK_HOURS`).
    update_check: Option<u64>,
    /// Entra ID recipients (`ENTRA_ENABLED` …).
    entra: Option<entra::EntraConfig>,
}

struct Session {
    username: String,
    expires: i64,
}

pub struct Inner {
    cfg: Config,
    pub db: Mutex<Connection>,
    pub settings: RwLock<Settings>,
    /// Incidents clients may currently see; rebuilt by `refresh`.
    pub live: RwLock<Arc<Vec<Incident>>>,
    /// Bumped whenever `live` or the display settings change; wakes long-polls.
    pub rev: watch::Sender<u64>,
    directory: RwLock<ad::Directory>,
    sessions: Mutex<HashMap<String, Session>>,
    /// Desktops seen since the last flush: (computer, user) -> (user, client version, time, Entra
    /// identity). On a terminal server every session is one entry.
    seen: Mutex<HashMap<(String, String), Seen>>,
    uplink: Mutex<uplink::UplinkState>,
    license: Mutex<license::LicenseState>,
    m365: Mutex<m365::M365State>,
    update: Mutex<update::UpdateState>,
    /// Version of the installer on offer, by file and modification time (read once per change).
    msi_version: Mutex<Option<(std::path::PathBuf, std::time::SystemTime, Option<String>)>>,
    /// Signalled when something the hub report covers changes here (a hub message approved,
    /// discarded or resolved, settings, groups), so the report goes out at once instead of
    /// after the running long-poll.
    uplink_wake: Notify,
    /// Notification groups (`team:<name>`), kept in memory for fast matching.
    pub teams: RwLock<Vec<store::Team>>,
    /// Rules of the silent alarm and rules for monitoring events, in their order. Kept in memory
    /// so that an alarm or an event does not read thousands of rules from the database; replaced
    /// as a whole whenever they change.
    pub alarm_rules: RwLock<Arc<Vec<store::AlarmRule>>>,
    pub monitoring_rules: RwLock<Arc<Vec<store::Rule>>>,
    /// Kinds of message with an uploaded sound -> short hash of the file.
    pub sounds: RwLock<HashMap<String, String>>,
    /// Microsoft Graph with the customer's app registration (Entra ID recipients).
    graph: Option<Arc<graph::Graph>>,
    /// Members of the Entra ID recipients in use.
    pub entra: RwLock<entra::Snapshot>,
    /// Checked client tokens and the tenant's signing keys.
    identities: Mutex<entra::Identities>,
    /// Signalled when a new Entra ID recipient is chosen, so it is read at once.
    entra_wake: Notify,
    /// Desks that have been given a running message.
    delivered: Mutex<reach::Delivered>,
    ext: Option<Extension>,
}
pub type App = Arc<Inner>;
/// A desktop's last contact: user, client version, time, checked Entra ID identity.
type Seen = (String, String, i64, Option<entra::Verified>);

impl Inner {
    fn m365_cfg(&self) -> Option<&m365::M365Config> {
        self.cfg.m365.as_ref()
    }
    /// Add-ons have their own releases, so the check for Notiflag releases is off for them.
    fn update_check_enabled(&self) -> bool {
        self.cfg.update_check.is_some() && self.ext.is_none()
    }
}

/// Hooks for add-ons (for example a service-provider hub) built on this server.
pub struct Extension {
    /// Shown in /api/meta.
    pub name: &'static str,
    /// Product name and version shown in the web UI instead of the core's, e.g. "Notiflag Hub"
    /// and `env!("CARGO_PKG_VERSION")` of the add-on. The core version is shown next to it.
    pub product: &'static str,
    pub version: &'static str,
    /// Extra recipient kinds (`kind:value`) accepted for messages. They never match this
    /// server's own desktops; the extension decides where they go.
    pub target_kinds: &'static [&'static str],
    /// SQL run at every start (use CREATE TABLE IF NOT EXISTS).
    pub schema: &'static str,
    /// Adds routes to the server.
    pub routes: fn(Router<App>) -> Router<App>,
    /// Extra fields merged into /api/admin/targets (values for the recipient picker).
    pub targets: fn(&App) -> Value,
    /// Adds fields to a message in the admin list.
    pub decorate: fn(&Connection, &Incident, &mut Value),
    /// JavaScript served as /ext.js and loaded by the admin UI after app.js.
    pub script: &'static str,
    /// Built-in language files (code, JSON) with the add-on's own texts, English among them.
    /// They are merged into the server's languages: the UI gets them with `Notiflag.t`, uploaded
    /// language files may translate them, and missing texts fall back to English. Keys must not
    /// clash with the core's; API errors use keys starting with `err_`. Check them in a test
    /// with [`i18n::check_builtin`].
    pub locales: &'static [(&'static str, &'static str)],
}

// ---- helpers -----------------------------------------------------------------

fn env_get(key: &str, default: &str) -> String {
    env::var(key).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| default.to_owned())
}
/// DATABASE_PATH, else /data/notiflag.sqlite.
pub(crate) fn database_path() -> String {
    env_get("DATABASE_PATH", "/data/notiflag.sqlite")
}
fn env_bool(key: &str, default: bool) -> bool {
    match env::var(key).ok().map(|s| s.trim().to_ascii_lowercase()) {
        None => default,
        Some(v) if v.is_empty() => default,
        Some(v) if ["true", "yes", "1", "on"].contains(&v.as_str()) => true,
        Some(v) if ["false", "no", "0", "off"].contains(&v.as_str()) => false,
        Some(v) => entra::stop(&format!("{key}={v} is not valid (use yes or no)")),
    }
}
/// `HUB_URL` and `HUB_TOKEN`: both or neither. `None` without a hub.
fn hub_config(url: &str, token: &str) -> Result<Option<(String, String)>, &'static str> {
    let (url, token) = (url.trim().trim_end_matches('/'), token.trim());
    let local = url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost");
    match (url.is_empty(), token.is_empty()) {
        (true, true) => Ok(None),
        (false, true) => {
            Err("HUB_URL is set, but HUB_TOKEN is empty: set both (your service provider gives you the two lines) or neither")
        }
        (true, false) => {
            Err("HUB_TOKEN is set, but HUB_URL is empty: set both (your service provider gives you the two lines) or neither")
        }
        _ if !(url.starts_with("https://") || local) => Err("HUB_URL must be an https:// address"),
        _ if token.len() < 20 => Err("HUB_TOKEN is too short: copy the complete token from your service provider"),
        _ => Ok(Some((url.to_string(), token.to_string()))),
    }
}
pub(crate) fn env_num<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}
pub fn internal(e: impl std::fmt::Display) -> HttpError {
    error!("internal error: {e}");
    (StatusCode::INTERNAL_SERVER_ERROR, i18n::en("err_internal"))
}
/// 400 with the English text of `key` (see `err_*` in locales/en.json); the web UI shows it in
/// its own language. Any other text is sent as it is.
/// The version this server shows and reports: the release from the pipeline (`0.11.0`,
/// `0.11.0-rc.1`, `0.11.0-edge`), else the crate version marked as a build of its own.
pub const VERSION: &str = match option_env!("NOTIFLAG_VERSION") {
    Some(v) if !v.is_empty() => v,
    _ => concat!(env!("CARGO_PKG_VERSION"), "-dev"),
};

pub fn bad(key: &str) -> HttpError {
    (StatusCode::BAD_REQUEST, i18n::en(key))
}
pub fn ok() -> Api {
    Ok(Json(json!({"ok": true})))
}
fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}
pub fn sha256_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}
pub fn random_token() -> String {
    format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple())
}
pub fn bearer(headers: &HeaderMap) -> &str {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("")
        .trim()
}
fn valid_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn clean(s: &str, max: usize) -> String {
    s.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect()
}

/// Rebuilds the client-visible incident list and wakes waiting clients if it changed.
pub fn refresh(app: &App) {
    let resolved_seconds = app.settings.read().unwrap().resolved_seconds;
    // Held until the list is in place, so that an older one never replaces a newer one.
    let db = app.db.lock().unwrap();
    match store::live_incidents(&db, resolved_seconds) {
        Ok(list) => {
            let changed = **app.live.read().unwrap() != list;
            if changed {
                *app.live.write().unwrap() = Arc::new(list);
                app.rev.send_modify(|v| *v += 1);
            }
        }
        Err(e) => error!("refresh failed: {e}"),
    }
}

// ---- authentication ------------------------------------------------------------

const COOKIE: &str = "sb_session";

fn session_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .map(str::trim)
        .find_map(|c| c.strip_prefix(COOKIE).and_then(|rest| rest.strip_prefix('=')).map(str::to_owned))
}

fn session_user(app: &App, headers: &HeaderMap) -> Result<String, HttpError> {
    let denied = || (StatusCode::UNAUTHORIZED, i18n::en("err_sign_in"));
    let sid = session_id(headers).ok_or_else(denied)?;
    let username = {
        let sessions = app.sessions.lock().unwrap();
        let s = sessions.get(&sid).ok_or_else(denied)?;
        if s.expires < now() {
            return Err(denied());
        }
        s.username.clone()
    };
    // In directory mode the admin right is re-checked on every request, so removing
    // someone from the admin group takes effect at the next directory sync.
    if let Some(adc) = &app.cfg.ad {
        let dir = app.directory.read().unwrap();
        let allowed = dir.users.get(&username).is_some_and(|p| ad::is_admin(p, &adc.admin_group));
        if !allowed {
            return Err((StatusCode::FORBIDDEN, i18n::en("err_admin_group")));
        }
    }
    Ok(username)
}

/// Who is acting: the signed-in user, or "api" for the ADMIN_TOKEN.
pub fn actor(app: &App, headers: &HeaderMap) -> Result<String, HttpError> {
    if same(bearer(headers), &app.cfg.admin_token) {
        return Ok("api".into());
    }
    session_user(app, headers)
}

pub fn admin(app: &App, headers: &HeaderMap) -> Result<(), HttpError> {
    actor(app, headers).map(|_| ())
}

#[derive(Deserialize)]
struct LoginForm {
    #[serde(default)]
    username: String,
    password: String,
}

async fn login(State(app): State<App>, Json(form): Json<LoginForm>) -> Result<Response, HttpError> {
    let username = match check_login(&app, form).await {
        Some(u) => u,
        None => {
            // Flat delay on failure: cheap brute-force damping without state.
            tokio::time::sleep(Duration::from_millis(1200)).await;
            return Err((StatusCode::UNAUTHORIZED, i18n::en("err_credentials")));
        }
    };
    let sid = random_token();
    {
        let mut sessions = app.sessions.lock().unwrap();
        let t = now();
        sessions.retain(|_, s| s.expires > t);
        sessions.insert(sid.clone(), Session { username: username.clone(), expires: t + app.cfg.session_hours * 3600 });
    }
    let cookie =
        format!("{COOKIE}={sid}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age={}", app.cfg.session_hours * 3600);
    let mut response = Json(json!({"ok": true, "username": username})).into_response();
    response.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&cookie).map_err(internal)?);
    Ok(response)
}

async fn check_login(app: &App, form: LoginForm) -> Option<String> {
    let Some(adc) = app.cfg.ad.clone() else {
        return same(&form.password, &app.cfg.admin_token).then(|| "admin".to_string());
    };
    let username = form.username.trim().rsplit('\\').next().unwrap_or("").to_lowercase();
    if username.is_empty() || username.len() > 128 || form.password.is_empty() {
        return None;
    }
    let dn = {
        let dir = app.directory.read().unwrap();
        let person = dir.users.get(&username)?;
        if !ad::is_admin(person, &adc.admin_group) {
            return None;
        }
        person.dn.clone()
    };
    let password = form.password;
    let result = tokio::task::spawn_blocking(move || ad::check_password(&adc, &dn, &password)).await;
    matches!(result, Ok(Ok(()))).then_some(username)
}

async fn logout(State(app): State<App>, headers: HeaderMap) -> Response {
    if let Some(sid) = session_id(&headers) {
        app.sessions.lock().unwrap().remove(&sid);
    }
    let mut response = Json(json!({"ok": true})).into_response();
    let cookie = format!("{COOKIE}=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0");
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

async fn me(State(app): State<App>, headers: HeaderMap) -> Api {
    let username = session_user(&app, &headers)?;
    Ok(Json(json!({"username": username})))
}

// ---- public metadata -------------------------------------------------------------

async fn meta(State(app): State<App>, headers: HeaderMap) -> Api {
    let s = app.settings.read().unwrap().clone();
    let has_logo = {
        let db = app.db.lock().unwrap();
        store::logo(&db).map_err(internal)?.is_some()
    };
    // Files added to the folder by hand show up without a restart.
    i18n::locales().reload();
    let languages = i18n::locales().menu();
    Ok(Json(json!({
        "version": VERSION,
        "ui": ui_id(&app),
        "mode": if app.cfg.ad.is_some() { "directory" } else { "standalone" },
        "name": s.name, "subtitle": i18n::or_standard(&s.subtitle, &s.language, "brand_subtitle_default"), "color": s.color, "language": s.language,
        "has_logo": has_logo, "languages": languages,
        "uplink": app.cfg.uplink.is_some(),
        "extension": app.ext.as_ref().map(|e| e.name), "script": app.ext.as_ref().is_some_and(|e| !e.script.is_empty()),
        "product": app.ext.as_ref().map(|e| e.product), "product_version": app.ext.as_ref().map(|e| e.version),
        // So the web UI knows without asking /api/me, whose 401 the browser logs as an error.
        "signed_in": session_user(&app, &headers).is_ok(),
    })))
}

/// Changes with every change of the web UI (the add-on's part included), so an open page notices
/// that the server has a newer one. The version is not enough: builds of one's own keep theirs.
fn ui_id(app: &App) -> String {
    use sha2::{Digest, Sha256};
    static CORE: std::sync::LazyLock<Sha256> = std::sync::LazyLock::new(|| {
        Sha256::new().chain_update(include_str!("../static/index.html")).chain_update(include_str!("../static/app.js"))
    });
    let hash = CORE.clone().chain_update(app.ext.as_ref().map_or("", |e| e.script)).finalize();
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

async fn logo(State(app): State<App>) -> Result<Response, HttpError> {
    let found = {
        let db = app.db.lock().unwrap();
        store::logo(&db).map_err(internal)?
    };
    let (data, mime) = found.ok_or((StatusCode::NOT_FOUND, "No logo".to_string()))?;
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "no-cache".to_string())], data).into_response())
}

async fn locale(Path(name): Path<String>) -> Result<Response, HttpError> {
    let texts = i18n::locales()
        .get(&name.to_ascii_lowercase())
        .ok_or_else(|| (StatusCode::NOT_FOUND, i18n::en("err_language_unknown")))?;
    let body = serde_json::to_string_pretty(&*texts).unwrap_or_default();
    Ok(([(header::CONTENT_TYPE, "application/json; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], body)
        .into_response())
}

/// Languages with where they come from and how much is still English.
async fn list_locales(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    i18n::locales().reload();
    Ok(Json(json!(i18n::locales().overview())))
}

/// Adds a language, or replaces texts of a built-in one, from an uploaded JSON file.
async fn put_locale(State(app): State<App>, headers: HeaderMap, Path(code): Path<String>, body: Bytes) -> Api {
    admin(&app, &headers)?;
    let text = std::str::from_utf8(&body).map_err(|_| bad("err_language_file"))?;
    let (code, odd) = i18n::locales()
        .save(&code, text)
        .map_err(|why| (StatusCode::BAD_REQUEST, format!("{}: {why}", i18n::en("err_language_file"))))?;
    info!("language file {code} stored");
    // The bar texts may have changed.
    app.rev.send_modify(|v| *v += 1);
    refresh(&app);
    Ok(Json(json!({"code": code, "placeholders": odd})))
}

/// Removes an uploaded language file; a built-in language keeps its own texts.
async fn delete_locale(State(app): State<App>, headers: HeaderMap, Path(code): Path<String>) -> Api {
    admin(&app, &headers)?;
    if !i18n::locales().remove(&code).map_err(internal)? {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_not_found")));
    }
    app.rev.send_modify(|v| *v += 1);
    refresh(&app);
    ok()
}

async fn index() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; frame-ancestors 'none'",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        include_str!("../static/index.html"),
    )
        .into_response()
}

async fn app_js() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")],
        include_str!("../static/app.js"),
    )
        .into_response()
}

// ---- desktop clients ---------------------------------------------------------------

#[derive(Deserialize)]
struct ClientQuery {
    user: Option<String>,
    computer: Option<String>,
    version: Option<String>,
    rev: Option<u64>,
    wait: Option<u64>,
}

/// Who sits at a desktop, as far as the server knows.
#[derive(Clone, Copy, Default)]
pub(crate) struct Desk<'a> {
    pub user: &'a str,
    pub computer: &'a str,
    pub person: Option<&'a ad::Person>,
    /// Checked Entra ID identity, with the members of the Entra recipients.
    pub entra: Option<&'a entra::Verified>,
    pub snapshot: Option<&'a entra::Snapshot>,
}

/// One plain recipient: computer pattern, directory user, group or OU, or Entra ID recipient.
fn matches_target(t: &str, d: &Desk) -> bool {
    let (user, computer, person) = (d.user, d.computer, d.person);
    if let Some(m) = d.snapshot.and_then(|snap| entra::matches(t, d.entra, snap)) {
        return m;
    }
    match t.split_once(':') {
        Some(("host", pattern)) => !computer.is_empty() && glob::matches(pattern, computer),
        Some(("user", name)) => person.is_some() && name.eq_ignore_ascii_case(user),
        Some(("group", dn)) => person.is_some_and(|p| p.groups.contains(&dn.to_lowercase())),
        Some(("ou", dn)) => person.is_some_and(|p| p.dn.to_lowercase().ends_with(&format!(",{}", dn.to_lowercase()))),
        _ => false,
    }
}

pub(crate) fn visible_with(i: &Incident, d: &Desk, teams: &[store::Team]) -> bool {
    i.targets.is_empty() || matches_any(&i.targets, d, teams)
}

/// Whether one of these recipients is this desk; an empty list is nobody.
pub(crate) fn matches_any(targets: &[String], d: &Desk, teams: &[store::Team]) -> bool {
    plain_targets(targets, teams).any(|t| matches_target(t, d))
}

/// These recipients, with the members in the place of each notification group. A group that does
/// not exist has none.
pub(crate) fn plain_targets<'a>(targets: &'a [String], teams: &'a [store::Team]) -> impl Iterator<Item = &'a str> {
    targets.iter().flat_map(|t| {
        let members: &[String] = match t.split_once(':') {
            Some(("team", name)) => teams
                .iter()
                .find(|team| team.name.eq_ignore_ascii_case(name.trim()))
                .map_or(&[], |team| team.targets.as_slice()),
            _ => std::slice::from_ref(t),
        };
        members.iter().map(String::as_str)
    })
}

#[cfg(test)]
fn visible(i: &Incident, user: &str, computer: &str, person: Option<&ad::Person>) -> bool {
    visible_with(i, &Desk { user, computer, person, ..Desk::default() }, &[])
}

/// Takes the contacts waiting to be stored, of one computer or of all, oldest first. Only with the
/// database locked, until they are stored: a goodbye in between would otherwise be undone by them.
fn take_seen(
    _db: &Connection,
    seen: &Mutex<HashMap<(String, String), Seen>>,
    of: Option<&str>,
) -> Vec<store::SeenClient> {
    let mut taken = Vec::new();
    seen.lock().unwrap().retain(|(computer, _), contact| {
        if of.is_some_and(|of| of != computer) {
            return true;
        }
        let (user, version, seen, who) = std::mem::take(contact);
        let entra_oid = who.map(|w| w.oid).unwrap_or_default();
        taken.push(store::SeenClient { computer: computer.clone(), user, version, seen, entra_oid });
        false
    });
    // The computer list shows who was there last.
    taken.sort_by_key(|c| c.seen);
    taken
}

/// A client says goodbye (sign-out, shutdown, sleep): its session ends at once, also for the silent
/// alarm. With the last session the overview of computers that stopped contacting the server leaves
/// the computer out. The client's next request makes it count again.
async fn client_bye(State(app): State<App>, headers: HeaderMap, Query(q): Query<ClientQuery>) -> Api {
    if !same(bearer(&headers), &app.cfg.client_token) {
        return Err((StatusCode::UNAUTHORIZED, "Client token required".into()));
    }
    let user = clean(q.user.as_deref().unwrap_or(""), 200);
    let computer = clean(q.computer.as_deref().unwrap_or(""), 200).to_lowercase();
    let key = if computer.is_empty() { user.to_lowercase() } else { computer };
    if !key.is_empty() {
        let db = app.db.lock().unwrap();
        let waiting = take_seen(&db, &app.seen, Some(&key));
        store::sign_off(&db, &waiting, &key, &user, now()).map_err(internal)?;
    }
    ok()
}

/// Computers that stopped contacting the server (see overdue.rs), with the groups in use they
/// belong to through their last user, for grouping the list.
async fn overdue_api(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let t = now();
    let minutes = app.settings.read().unwrap().overdue_minutes;
    let list = { store::computers(&app.db.lock().unwrap(), t - overdue::ACTIVE_WINDOW) }.map_err(internal)?;
    let started = overdue::server_started();
    let active = list.iter().filter(|c| overdue::active(c, t)).count();
    // Groups worth grouping by: AD groups and OUs, Entra groups and notification groups used as
    // recipients somewhere. No new sources: what the server knows anyway.
    let mut groups: Vec<String> = entra::recipients_in_use(&app)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?
        .into_iter()
        .filter(|t| matches!(t.split_once(':').map(|(k, _)| k), Some("group" | "ou" | "entra-group" | "team")))
        .collect();
    groups.sort();
    groups.dedup();
    let teams = app.teams.read().unwrap().clone();
    let dir = app.directory.read().unwrap();
    let snapshot = app.entra.read().unwrap();
    let computers: Vec<Value> = list
        .iter()
        .filter(|c| overdue::overdue(c, t, minutes, started))
        .map(|c| {
            let user = c.user.rsplit('\\').next().unwrap_or("").to_lowercase();
            let who = (!c.entra_oid.is_empty()).then(|| entra::Verified { oid: c.entra_oid.clone() });
            let desk = Desk {
                user: &user,
                computer: &c.computer,
                person: dir.users.get(&user),
                entra: who.as_ref(),
                snapshot: Some(&snapshot),
            };
            let mine: Vec<&String> =
                groups.iter().filter(|g| matches_any(std::slice::from_ref(*g), &desk, &teams)).collect();
            json!({"computer": c.computer, "user": c.user, "version": c.version, "last_seen": c.last_seen, "groups": mine})
        })
        .collect();
    Ok(Json(json!({"minutes": minutes, "now": t, "active": active, "computers": computers})))
}

async fn client_state(State(app): State<App>, headers: HeaderMap, Query(q): Query<ClientQuery>) -> Api {
    if !same(bearer(&headers), &app.cfg.client_token) {
        return Err((StatusCode::UNAUTHORIZED, "Client token required".into()));
    }
    let who = entra::identity(&app, headers.get("x-notiflag-identity").and_then(|v| v.to_str().ok())).await;
    {
        // Remember the desktop (flushed to the database by housekeeping).
        let user = clean(q.user.as_deref().unwrap_or(""), 200);
        let computer = clean(q.computer.as_deref().unwrap_or(""), 200).to_lowercase();
        let version = clean(q.version.as_deref().unwrap_or(""), 30);
        let key = if computer.is_empty() { user.to_lowercase() } else { computer };
        if !key.is_empty() {
            app.seen.lock().unwrap().insert((key, store::short_user(&user)), (user, version, now(), who.clone()));
        }
    }
    // Long-poll: a client that already has the current revision waits for the next change.
    let mut rx = app.rev.subscribe();
    let current = *rx.borrow_and_update();
    if q.rev == Some(current) {
        let wait = q.wait.unwrap_or(25).clamp(1, 55);
        let _ = tokio::time::timeout(Duration::from_secs(wait), rx.changed()).await;
    }
    let rev = *app.rev.borrow();
    let user = q.user.as_deref().unwrap_or("").rsplit('\\').next().unwrap_or("").to_lowercase();
    let computer = q.computer.as_deref().unwrap_or("").trim().to_string();
    let (person, directory_ready) = {
        let dir = app.directory.read().unwrap();
        (dir.users.get(&user).cloned(), dir.last_sync.is_some())
    };
    let me = alarm::desktop_name(q.user.as_deref().unwrap_or(""), &computer);
    // Both at once: a group that just got another name must not hide its messages for a moment.
    let (live, teams) = {
        let live = app.live.read().unwrap();
        (live.clone(), app.teams.read().unwrap().clone())
    };
    let snapshot = app.entra.read().unwrap();
    let desk = Desk {
        user: &user,
        computer: &computer,
        person: person.as_ref(),
        entra: who.as_ref(),
        snapshot: Some(&snapshot),
    };
    let shown: Vec<&Incident> =
        live.iter().filter(|i| visible_with(i, &desk, &teams) && !alarm::hidden_for(i, &user, &computer)).collect();
    if !shown.is_empty() {
        app.delivered.lock().unwrap().note(shown.iter().copied(), &computer, &user);
    }
    let incidents: Vec<Value> = shown
        .iter()
        .map(|i| {
            let mut v =
                json!({"id": i.id, "title": i.title, "message": i.message, "severity": i.severity, "status": i.status});
            if let Some(a) = i.alarm.as_ref() {
                if let Some(by) = a.claimed_by.as_deref() {
                    v["claimed_by"] = json!(by);
                    // The one who claimed it gets the all-clear on their bar after a while.
                    if !me.is_empty() && by.eq_ignore_ascii_case(&me) {
                        v["clear_in"] = json!(alarm::clear_in(a, store::now()));
                    }
                }
            }
            v
        })
        .collect();
    let s = app.settings.read().unwrap().clone();
    // Whether this desktop gets the admin message when only this server is down.
    let offline_admin = s.offline_enabled && matches_any(&s.offline_admin_recipients, &desk, &teams);
    // Right after a start the directory is not read yet: a "no" could be wrong, and the desktop
    // would keep it. It keeps its previous answer instead.
    let offline_admin_pending = !offline_admin && s.offline_enabled && app.cfg.ad.is_some() && !directory_ready;
    drop(snapshot);
    let std = |own: &str, key: &str| i18n::or_standard(own, &s.language, key);
    Ok(Json(json!({
        "rev": rev,
        "incidents": incidents,
        "resolved_display_seconds": s.resolved_seconds,
        "directory_ready": directory_ready,
        "display": {
            "position": s.position, "all_monitors": s.all_monitors, "height_px": s.height_px,
            "initial_height_px": s.initial_height_px, "initial_seconds": s.initial_seconds,
            "over_fullscreen": s.over_fullscreen, "rdp_mode": s.rdp_mode,
            "labels": {"error": std(&s.label_error, "bar_label_error"), "warning": std(&s.label_warning, "bar_label_warning"),
                       "info": std(&s.label_info, "bar_label_info"), "resolved": std(&s.label_resolved, "bar_label_resolved"),
                       // A silent alarm that got the all-clear (clients from 0.11.0 on; older ones show "resolved").
                       "all_clear": std("", "bar_label_all_clear"),
                       "alarm": std(&s.label_alarm, "bar_label_alarm"),
                       "claim_hint": std(&s.label_claim_hint, "claim_hint_default"),
                       "claim_question": std(&s.label_claim_question, "claim_question_default"),
                       "claim_title": std(&s.label_alarm, "bar_label_alarm"), "claimed": std(&s.label_claimed, "claimed_default"),
                       "clear_hint": std(&s.label_clear_hint, "clear_hint_default"),
                       "clear_question": std(&s.label_clear_question, "clear_question_default"),
                       // Hides the offline message (clients from 0.13.1 on).
                       "dismiss": std("", "offline_dismiss_label")},
            "sounds": sound::for_clients(&s, &app.sounds.read().unwrap()),
            // What the desktop shows on its own when it cannot reach this server (clients from
            // 0.13 on; they keep it on disk). Empty texts are filled with the standard ones here.
            "offline": {
                "enabled": s.offline_enabled, "after_value": s.offline_after_value, "after_unit": s.offline_after_unit,
                "severity": s.offline_severity, "title": std(&s.offline_title, "offline_title_default"),
                "message": std(&s.offline_message, "offline_message_default"),
                "checks": s.offline_checks,
                // Clients from 0.13.1 on; 0.13.0 ignores these three.
                "dismiss": s.offline_dismiss, "quiet_away": s.offline_quiet_away, "off": s.offline_off,
                // Texts per cause; a cause without its own text uses `title`/`message`.
                "causes": {
                    "no_network": {"title": std(&s.offline_no_network_title, "offline_no_network_title_default"),
                                   "message": std(&s.offline_no_network_message, "offline_no_network_message_default")},
                    "dns": {"title": std(&s.offline_dns_title, "offline_dns_title_default"),
                            "message": std(&s.offline_dns_message, "offline_dns_message_default")},
                    "local_network": {"title": std(&s.offline_local_network_title, "offline_local_network_title_default"),
                                      "message": std(&s.offline_local_network_message, "offline_local_network_message_default")},
                    "internet": {"title": std(&s.offline_internet_title, "offline_internet_title_default"),
                                 "message": std(&s.offline_internet_message, "offline_internet_message_default")},
                },
                "admin": offline_admin,
                "admin_pending": offline_admin_pending,
                "admin_title": if offline_admin { std(&s.offline_admin_title, "offline_admin_title_default") } else { String::new() },
                "admin_message": if offline_admin { std(&s.offline_admin_message, "offline_admin_message_default") } else { String::new() },
            },
        },
        // Present only while the silent alarm is on; the desktop registers the hotkey then.
        "alarm": s.alarm_enabled.then(|| json!({"hotkey": s.alarm_hotkey, "double_press": s.alarm_double_press})),
        // Present when Entra ID recipients are on: the client then proves its account.
        "entra": app.cfg.entra.as_ref().map(|c| json!({"client_id": c.client_id})),
    })))
}

// ---- incidents (admin) ---------------------------------------------------------------

/// Recipients (and sources) per list at most, and the length of the part after `kind:`.
pub const MAX_TARGETS: usize = 50;
pub const MAX_TARGET_VALUE: usize = 400;
/// The kinds of recipients this server itself knows; add-ons may bring more.
pub const TARGET_KINDS: [&str; 7] = ["host", "user", "group", "ou", "team", "entra-group", "entra-user"];
/// Severities of a message.
pub const SEVERITIES: [&str; 3] = ["error", "warning", "info"];

pub(crate) fn check_targets(app: &App, targets: &[String]) -> Result<Vec<String>, HttpError> {
    if targets.len() > MAX_TARGETS {
        return Err(bad("err_targets_max"));
    }
    let mut out = Vec::new();
    for t in targets {
        let (kind, value) = t.split_once(':').ok_or_else(|| bad("err_target_format"))?;
        let value = value.trim();
        if value.is_empty() || value.len() > MAX_TARGET_VALUE {
            return Err(bad("err_target_value"));
        }
        match kind {
            "host" => {}
            "group" | "ou" | "user" if app.cfg.ad.is_some() => {}
            "group" | "ou" | "user" => return Err(bad("err_directory_off")),
            "team" if app.teams.read().unwrap().iter().any(|t| t.name.eq_ignore_ascii_case(value)) => {}
            "team" => return Err(bad("err_unknown_team")),
            "entra-group" | "entra-user" if app.cfg.entra.is_none() => return Err(bad("err_entra_off")),
            "entra-group" | "entra-user" => {
                if !entra::is_guid(value) {
                    return Err(bad("err_target_value"));
                }
                out.push(format!("{kind}:{}", value.to_ascii_lowercase()));
                // Read the members now if this recipient is new.
                app.entra_wake.notify_one();
                continue;
            }
            // Not supported on purpose, see "No device groups" in docs/en/entra-id.md.
            "entra-device-group" => return Err(bad("err_entra_device_group")),
            kind if app.ext.as_ref().is_some_and(|e| e.target_kinds.contains(&kind)) => {}
            _ => return Err(bad("err_target_kind")),
        }
        out.push(format!("{kind}:{value}"));
    }
    Ok(out)
}

pub(crate) fn check_severity(raw: Option<&str>) -> Result<String, HttpError> {
    let s = raw.unwrap_or("error").to_ascii_lowercase();
    if SEVERITIES.contains(&s.as_str()) {
        Ok(s)
    } else {
        Err(bad("err_severity"))
    }
}

#[derive(Deserialize)]
struct NewIncident {
    title: String,
    #[serde(default)]
    message: String,
    severity: Option<String>,
    #[serde(default)]
    targets: Vec<String>,
    starts_at: Option<i64>,
    ends_at: Option<i64>,
}

fn create(app: &App, form: NewIncident, source: &str, by: &str) -> Api {
    let title = clean(&form.title, 120);
    if title.is_empty() {
        return Err(bad("err_title"));
    }
    let t = now();
    let starts_at = form.starts_at.filter(|v| *v > t).unwrap_or(t);
    if form.ends_at.is_some_and(|end| end <= starts_at) {
        return Err(bad("err_end_before_start"));
    }
    let incident = Incident {
        id: uuid::Uuid::new_v4().to_string(),
        title,
        message: clean(&form.message, 1500),
        severity: check_severity(form.severity.as_deref())?,
        targets: check_targets(app, &form.targets)?,
        status: "active".into(),
        source: source.into(),
        ext_key: None,
        created_at: t,
        starts_at,
        ends_at: form.ends_at,
        resolved_at: None,
        created_by: by.into(),
        approved_by: None,
        resolved_by: None,
        alarm: None,
    };
    {
        let db = app.db.lock().unwrap();
        store::insert_incident(&db, &incident).map_err(internal)?;
    }
    refresh(app);
    Ok(Json(json!(incident)))
}

async fn create_incident(State(app): State<App>, headers: HeaderMap, Json(form): Json<NewIncident>) -> Api {
    let by = actor(&app, &headers)?;
    create(&app, form, "manual", &by)
}

async fn list_incidents(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let t = now();
    let list: Vec<Value> = {
        let db = app.db.lock().unwrap();
        reach::flush(&app, &db);
        let reached = store::reached(&db).map_err(internal)?;
        let mut changed = store::all_changed(&db).map_err(internal)?;
        store::recent_incidents(&db, 200)
            .map_err(internal)?
            .into_iter()
            .map(|i| {
                let mut v = json!(i);
                // On how many desks it arrived; null where nobody counted.
                let begun = matches!(i.status.as_str(), "active" | "resolved") && i.starts_at <= t;
                v["reached"] = json!(reached.get(&i.id).filter(|_| begun));
                changed.remove(&i.id).unwrap_or_default().add_to(&mut v);
                if let Some(ext) = &app.ext {
                    (ext.decorate)(&db, &i, &mut v);
                }
                v
            })
            .collect()
    };
    Ok(Json(json!({"incidents": list, "now": t})))
}

fn change(app: &App, result: store::DbResult<usize>) -> Api {
    if result.map_err(internal)? == 0 {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_not_found_state")));
    }
    refresh(app);
    app.uplink_wake.notify_one();
    ok()
}

async fn resolve_incident(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    let by = actor(&app, &headers)?;
    let result = { store::resolve_incident(&app.db.lock().unwrap(), &id, &by) };
    change(&app, result)
}
async fn publish_incident(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    let by = actor(&app, &headers)?;
    let result = { store::publish_incident(&app.db.lock().unwrap(), &id, &by) };
    change(&app, result)
}
async fn delete_incident(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    let by = actor(&app, &headers)?;
    let result = {
        let db = app.db.lock().unwrap();
        // Drafts from the hub are declined rather than deleted (see store::discard_incident).
        match store::incident(&db, &id) {
            Ok(Some(i)) if i.source == uplink::SOURCE && i.status == "draft" => store::discard_incident(&db, &id, &by),
            _ => store::delete_incident(&db, &id),
        }
    };
    change(&app, result)
}

// ---- settings (admin) ------------------------------------------------------------------

fn sanitize(mut s: Settings) -> Result<Settings, HttpError> {
    s.name = clean(&s.name, 70);
    s.subtitle = clean(&s.subtitle, 140);
    s.language = s.language.trim().to_ascii_lowercase();
    if s.name.is_empty() || !valid_color(&s.color) || !i18n::valid_code(&s.language) {
        return Err(bad("err_branding"));
    }
    s.position = if s.position == "bottom" { "bottom".into() } else { "top".into() };
    if !["publish", "approve", "off"].contains(&s.hub_messages.as_str()) {
        s.hub_messages = "publish".into();
    }
    if !["overlay", "windowed", "hide"].contains(&s.rdp_mode.as_str()) {
        s.rdp_mode = "hide".into();
    }
    s.height_px = s.height_px.clamp(24, 160);
    s.initial_height_px = s.initial_height_px.clamp(s.height_px, 300);
    s.initial_seconds = s.initial_seconds.min(60);
    s.resolved_seconds = s.resolved_seconds.clamp(0, 3600);
    for label in
        [&mut s.label_error, &mut s.label_warning, &mut s.label_info, &mut s.label_resolved, &mut s.label_alarm]
    {
        *label = clean(label, 30).replace('\n', " ");
    }
    for label in [&mut s.label_claim_hint, &mut s.label_claimed, &mut s.label_clear_hint] {
        *label = clean(label, 80).replace('\n', " ");
    }
    for question in [&mut s.label_claim_question, &mut s.label_clear_question] {
        *question = clean(question, 400);
    }
    s.alarm_hotkey = alarm::parse_hotkey(&s.alarm_hotkey).ok_or_else(|| bad("err_hotkey"))?;
    s.alarm_title = clean(&s.alarm_title, 120).replace('\n', " ");
    s.alarm_message = clean(&s.alarm_message, 1500);
    for value in
        [&mut s.sound_alarm, &mut s.sound_error, &mut s.sound_warning, &mut s.sound_info, &mut s.sound_resolved]
    {
        sound::sanitize(value);
    }
    s.alarm_cooldown_seconds = s.alarm_cooldown_seconds.clamp(0, 86_400);
    s.alarm_minutes = s.alarm_minutes.clamp(0, 7 * 24 * 60);
    s.inbound_log_days = s.inbound_log_days.clamp(0, 90);
    s.inbound_log_max = s.inbound_log_max.clamp(100, 50_000);
    s.backup_keep = s.backup_keep.clamp(0, 365);
    s.overdue_minutes = s.overdue_minutes.clamp(2, 60);
    sanitize_offline(&mut s);
    sanitize_offline_checks(&mut s)?;
    Ok(s)
}

/// The message desktops show when this server is out of reach: limits as in the web interface.
fn sanitize_offline(s: &mut Settings) {
    if s.offline_after_unit != "attempts" {
        s.offline_after_unit = "minutes".into();
    }
    s.offline_after_value = if s.offline_after_unit == "attempts" {
        s.offline_after_value.clamp(2, 100)
    } else {
        s.offline_after_value.clamp(1, 60)
    };
    if !["info", "warning", "error"].contains(&s.offline_severity.as_str()) {
        s.offline_severity = "warning".into();
    }
    // Known causes only, each once, in a fixed order.
    s.offline_off =
        store::OFFLINE_CAUSES.iter().filter(|c| s.offline_off.iter().any(|o| o == *c)).map(|c| c.to_string()).collect();
    s.offline_title = clean(&s.offline_title, 120).replace('\n', " ");
    s.offline_message = clean(&s.offline_message, 1500);
    s.offline_admin_title = clean(&s.offline_admin_title, 120).replace('\n', " ");
    s.offline_admin_message = clean(&s.offline_admin_message, 1500);
    for (title, message) in [
        (&mut s.offline_no_network_title, &mut s.offline_no_network_message),
        (&mut s.offline_dns_title, &mut s.offline_dns_message),
        (&mut s.offline_local_network_title, &mut s.offline_local_network_message),
        (&mut s.offline_internet_title, &mut s.offline_internet_message),
    ] {
        *title = clean(title, 120).replace('\n', " ");
        *message = clean(message, 1500);
    }
}

pub(crate) const MAX_OFFLINE_CHECKS: usize = 5;

/// A target for the cross-check, normalised: `https://…`/`http://…`, or `host:port` with a host
/// name, an IPv4 address or an IPv6 address in brackets. `None` when it is neither.
pub(crate) fn offline_target(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.len() > 300 || t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
        return (!host.is_empty() && !host.starts_with(':')).then(|| t.to_string());
    }
    let (host, port) = t.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let ok = if let Some(v6) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        v6.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        !host.is_empty()
            && !host.starts_with(['-', '.'])
            && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    };
    ok.then(|| format!("{}:{port}", host.to_ascii_lowercase()))
}

/// The cross-check targets: at most 5, each a valid target; a missing name becomes the target.
fn sanitize_offline_checks(s: &mut Settings) -> Result<(), HttpError> {
    s.offline_checks.retain(|c| !(c.name.trim().is_empty() && c.target.trim().is_empty()));
    if s.offline_checks.len() > MAX_OFFLINE_CHECKS {
        return Err(bad("err_offline_checks_max"));
    }
    for c in &mut s.offline_checks {
        c.target = offline_target(&c.target).ok_or_else(|| bad("err_offline_check_target"))?;
        c.name = clean(&c.name, 40).replace('\n', " ");
        if c.scope != "external" {
            c.scope = "local".into();
        }
        if c.name.is_empty() {
            c.name = c.target.chars().take(40).collect();
        }
    }
    Ok(())
}

async fn get_settings(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    Ok(Json(json!(*app.settings.read().unwrap())))
}

/// The rules of the silent alarm have an address of their own (`/api/admin/alarm/rules`); a
/// list sent along here, as the web UI before 0.11 did, is ignored.
///
/// Settings missing in the request stay as they are: a page still open from before an update, or
/// a script written for an older version, does not know the newer ones and must not reset them.
async fn put_settings(State(app): State<App>, headers: HeaderMap, Json(form): Json<Value>) -> Api {
    admin(&app, &headers)?;
    let current = app.settings.read().unwrap().clone();
    let mut s = sanitize(merge_settings(&current, form)?)?;
    alarm::check_settings(&app, &mut s)?;
    s.offline_admin_recipients = check_targets(&app, &s.offline_admin_recipients)?;
    store_settings(&app, &s)?;
    Ok(Json(json!(s)))
}

/// `form` on top of the current settings; 422 when it does not fit, as for every other request.
fn merge_settings(current: &Settings, form: Value) -> Result<Settings, HttpError> {
    let refuse = |e: String| (StatusCode::UNPROCESSABLE_ENTITY, format!("Invalid settings: {e}"));
    let Value::Object(form) = form else { return Err(refuse("expected an object".into())) };
    let mut all = serde_json::to_value(current).map_err(internal)?;
    all.as_object_mut().ok_or_else(|| internal("settings are not an object"))?.extend(form);
    serde_json::from_value(all).map_err(|e| refuse(e.to_string()))
}

/// Saves checked settings and makes them apply.
pub(crate) fn store_settings(app: &App, s: &Settings) -> Result<(), HttpError> {
    {
        let db = app.db.lock().unwrap();
        store::save_settings(&db, s).map_err(internal)?;
        *app.settings.write().unwrap() = s.clone();
    }
    app.rev.send_modify(|v| *v += 1);
    refresh(app);
    app.uplink_wake.notify_one();
    Ok(())
}

async fn put_logo(State(app): State<App>, headers: HeaderMap, body: Bytes) -> Api {
    admin(&app, &headers)?;
    if body.is_empty() || body.len() > 1_000_000 {
        return Err(bad("err_logo_size"));
    }
    let mime = if body.starts_with(&[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) {
        "image/png"
    } else if body.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if body.len() > 12 && &body[..4] == b"RIFF" && &body[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return Err(bad("err_logo_type"));
    };
    let db = app.db.lock().unwrap();
    store::set_logo(&db, Some((&body[..], mime))).map_err(internal)?;
    ok()
}

async fn delete_logo(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let db = app.db.lock().unwrap();
    store::set_logo(&db, None).map_err(internal)?;
    ok()
}

/// The installer: an explicit CLIENT_MSI, else one placed in the data volume, else the one shipped in the image.
fn msi_path(cfg: &Config) -> Option<std::path::PathBuf> {
    let candidates: Vec<&str> = if cfg.client_msi.is_empty() {
        vec!["/data/Notiflag.msi", "/opt/notiflag/Notiflag.msi"]
    } else {
        vec![cfg.client_msi.as_str()]
    };
    candidates.into_iter().map(std::path::PathBuf::from).find(|p| p.is_file())
}

/// ProductVersion of the installer on offer, read again only when the file changes.
fn msi_version(app: &App) -> Option<String> {
    let path = msi_path(&app.cfg)?;
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
    let mut cache = app.msi_version.lock().unwrap();
    if let Some((p, m, v)) = cache.as_ref() {
        if *p == path && *m == modified {
            return v.clone();
        }
    }
    let version = std::fs::read(&path).ok().and_then(|data| mst::product_version(&data));
    *cache = Some((path, modified, version.clone()));
    version
}

fn read_msi(cfg: &Config) -> Result<Vec<u8>, HttpError> {
    let missing = || (StatusCode::NOT_FOUND, i18n::en("err_no_msi"));
    std::fs::read(msi_path(cfg).ok_or_else(missing)?).map_err(|_| missing())
}

fn download(content_type: &'static str, filename: &'static str, data: Vec<u8>) -> Response {
    let disposition = format!("attachment; filename=\"{filename}\"");
    ([(header::CONTENT_TYPE, content_type.to_string()), (header::CONTENT_DISPOSITION, disposition)], data)
        .into_response()
}

/// What an admin needs to roll out clients: the shared client token and whether an installer is on hand.
async fn deploy(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    Ok(Json(json!({
        "client_token": app.cfg.client_token, "has_msi": msi_path(&app.cfg).is_some(), "msi_version": msi_version(&app),
    })))
}

async fn client_msi(State(app): State<App>, headers: HeaderMap) -> Result<Response, HttpError> {
    admin(&app, &headers)?;
    Ok(download("application/x-msi", "Notiflag.msi", read_msi(&app.cfg)?))
}

#[derive(Deserialize)]
struct PackageQuery {
    server: String,
}

/// Only characters that are harmless inside a .cmd file.
fn script_safe(s: &str) -> bool {
    !s.is_empty() && s.len() <= 300 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b".:/_-".contains(&b))
}

fn install_scripts(server: &str, token: &str) -> (String, String, String) {
    let install = format!(
        "@echo off\r\nrem Installs or updates the client for all users of this computer. Run elevated.\r\n\
         msiexec /i \"%~dp0Notiflag.msi\" SERVERURL={server} CLIENTTOKEN={token} /qn /norestart\r\nexit /b %ERRORLEVEL%\r\n"
    );
    let uninstall =
        "@echo off\r\nmsiexec /x \"%~dp0Notiflag.msi\" /qn /norestart\r\nexit /b %ERRORLEVEL%\r\n".to_string();
    let readme = format!(
        "Client package for {server}\r\n\r\n\
         install.cmd    installs or updates silently (run as administrator or from your deployment tool)\r\n\
         uninstall.cmd  removes the client\r\n\
         Notiflag.mst   the same values as a transform, for Group Policy and tools without MSI parameters\r\n\r\n\
         Deployment tools can call the installer directly:\r\n\
         msiexec /i Notiflag.msi SERVERURL={server} CLIENTTOKEN=<token from install.cmd> /qn\r\n\r\n\
         The client starts at each user's next sign-in. The package contains the client token:\r\n\
         it lets a computer read messages and nothing else. Keep it inside your organisation.\r\n"
    );
    (install, uninstall, readme)
}

/// The server address for a package, checked together with the token.
fn package_server<'a>(app: &App, q: &'a PackageQuery) -> Result<&'a str, HttpError> {
    let server = q.server.trim().trim_end_matches('/');
    let local = server.starts_with("http://127.0.0.1") || server.starts_with("http://localhost");
    if !(server.starts_with("https://") || local) || !script_safe(server) {
        return Err(bad("err_server_url"));
    }
    if !script_safe(&app.cfg.client_token) {
        return Err(bad("err_client_token_chars"));
    }
    Ok(server)
}

fn client_transform(server: &str, token: &str) -> Result<Vec<u8>, HttpError> {
    mst::properties(&[("SERVERURL", server), ("CLIENTTOKEN", token)]).map_err(internal)
}

/// Transform with this server's address and token, for Group Policy and tools without MSI parameters.
async fn client_mst(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<PackageQuery>,
) -> Result<Response, HttpError> {
    admin(&app, &headers)?;
    let server = package_server(&app, &q)?;
    Ok(download("application/octet-stream", "Notiflag.mst", client_transform(server, &app.cfg.client_token)?))
}

/// The unchanged (signed) installer plus scripts filled in for this server, as one ZIP.
async fn client_package(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<PackageQuery>,
) -> Result<Response, HttpError> {
    admin(&app, &headers)?;
    let server = package_server(&app, &q)?;
    let msi = read_msi(&app.cfg)?;
    let mst = client_transform(server, &app.cfg.client_token)?;
    let (install, uninstall, readme) = install_scripts(server, &app.cfg.client_token);
    let archive = zip::archive(&[
        ("Notiflag.msi", &msi[..]),
        ("Notiflag.mst", &mst[..]),
        ("install.cmd", install.as_bytes()),
        ("uninstall.cmd", uninstall.as_bytes()),
        ("README.txt", readme.as_bytes()),
    ]);
    Ok(download("application/zip", "Notiflag-setup.zip", archive))
}

async fn targets(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let teams: Vec<String> = app.teams.read().unwrap().iter().map(|t| t.name.clone()).collect();
    // Computers that ran the client in the last 30 days, for picking them by name.
    let mut computers: Vec<String> = { store::computers(&app.db.lock().unwrap(), now() - uplink::ACTIVE_WINDOW) }
        .map_err(internal)?
        .into_iter()
        .map(|c| c.computer.to_uppercase())
        .collect();
    computers.sort();
    let extra = app.ext.as_ref().map(|e| (e.targets)(&app));
    let favourites = favourites::list(&app, &app.db.lock().unwrap())?;
    let dir = app.directory.read().unwrap();
    let mut users: Vec<&String> = dir.users.keys().collect();
    users.sort();
    let entra_names = match app.cfg.entra {
        Some(_) => Some(entra::names(&app.db.lock().unwrap()).map_err(internal)?),
        None => None,
    };
    let mut out = json!({
        "entra": entra_names.map(|names| json!({"names": names, "stale": entra::stale(&app)})),
        "directory": app.cfg.ad.is_some(),
        "teams": teams, "computers": computers, "favourites": favourites, "favourites_max": favourites::MAX,
        "groups": dir.groups, "ous": dir.ous, "users": users,
        "last_sync": dir.last_sync, "last_error": dir.last_error,
    });
    if let Some(Value::Object(extra)) = extra {
        for (key, value) in extra {
            out[key] = value;
        }
    }
    Ok(Json(out))
}

// ---- computers (admin) -----------------------------------------------------------------------

/// Desktops that contacted this server in the last 30 days, with their client version.
async fn computers(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let t = now();
    let list = { store::computers(&app.db.lock().unwrap(), t - uplink::ACTIVE_WINDOW) }.map_err(internal)?;
    Ok(Json(json!({
        "computers": list, "now": t, "server_version": VERSION, "msi_version": msi_version(&app),
        "entra_min_version": app.cfg.entra.as_ref().map(|_| entra::CLIENT_MIN),
    })))
}

/// After a restore: everything kept in memory is read again from the database.
pub(crate) fn reload_after_restore(app: &App) -> Result<(), HttpError> {
    let (settings, teams, alarm_rules, monitoring_rules, entra) = {
        let db = app.db.lock().unwrap();
        let settings = sanitize(initial_settings(&db)).unwrap_or_default();
        store::save_settings(&db, &settings).map_err(internal)?;
        *app.delivered.lock().unwrap() = reach::Delivered::load(&db).map_err(internal)?;
        (
            settings,
            store::teams(&db).map_err(internal)?,
            store::alarm_rules(&db).map_err(internal)?,
            store::rules(&db).map_err(internal)?,
            entra::load(&db).map_err(internal)?,
        )
    };
    *app.settings.write().unwrap() = settings;
    *app.teams.write().unwrap() = teams;
    *app.alarm_rules.write().unwrap() = Arc::new(alarm_rules);
    *app.monitoring_rules.write().unwrap() = Arc::new(monitoring_rules);
    *app.entra.write().unwrap() = entra;
    sound::reload(app)?;
    license::load(app);
    refresh(app);
    // Settings, groups and messages may all differ: desktops, the hub and Entra ID ask again.
    app.rev.send_modify(|v| *v += 1);
    app.uplink_wake.notify_one();
    app.entra_wake.notify_one();
    Ok(())
}

// ---- notification groups (admin) -----------------------------------------------------------

/// Who sees what may have changed: desktops ask again, and the hub gets the names.
fn teams_changed(app: &App) {
    app.rev.send_modify(|v| *v += 1);
    app.uplink_wake.notify_one();
}

#[derive(Deserialize)]
struct TeamForm {
    name: String,
    #[serde(default)]
    targets: Vec<String>,
    /// The service provider may address the group. Left out: unchanged, for a new group no.
    shared: Option<bool>,
}

async fn list_teams(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    Ok(Json(json!({"teams": *app.teams.read().unwrap()})))
}

fn save_team(app: &App, id: String, form: TeamForm) -> Api {
    let name = clean(&form.name, 60).replace('\n', " ");
    if name.is_empty() || name.contains([':', '/', '*', '?']) {
        return Err(bad("err_team_name"));
    }
    if form.targets.is_empty() {
        return Err(bad("err_team_members_none"));
    }
    let targets = check_targets(app, &form.targets)?;
    if targets.iter().any(|t| t.starts_with("team:")) {
        return Err(bad("err_team_members_kind"));
    }
    let team = {
        // Everything under one lock: a second change waits, and nothing is half done in between.
        let db = app.db.lock().unwrap();
        let before = app.teams.read().unwrap().iter().find(|t| t.id == id).cloned();
        let shared = form.shared.unwrap_or(before.as_ref().is_some_and(|t| t.shared));
        let team = store::Team { id, name, targets, shared };
        if store::team_name_taken(&db, &team.name, &team.id).map_err(internal)? {
            return Err((StatusCode::CONFLICT, i18n::en("err_team_exists")));
        }
        // Everything that names the group keeps reaching it when it gets another name.
        let old = before.map(|t| t.name).filter(|old| *old != team.name);
        let users = store::TeamUsers {
            settings: app.settings.read().unwrap().clone(),
            alarm_rules: app.alarm_rules.read().unwrap().to_vec(),
            monitoring_rules: app.monitoring_rules.read().unwrap().to_vec(),
        };
        let (teams, users) = store::save_team_everywhere(&db, &team, old.as_deref(), &users).map_err(internal)?;
        if old.is_some() {
            let live = store::live_incidents(&db, users.settings.resolved_seconds);
            // Messages and groups change together (see client_state): no desktop loses a message for a moment.
            let mut shown = app.live.write().unwrap();
            *app.teams.write().unwrap() = teams;
            match live {
                Ok(list) => *shown = Arc::new(list),
                Err(e) => error!("refresh failed: {e}"), // the housekeeping reads them again
            }
            drop(shown);
            *app.settings.write().unwrap() = users.settings;
            *app.alarm_rules.write().unwrap() = Arc::new(users.alarm_rules);
            *app.monitoring_rules.write().unwrap() = Arc::new(users.monitoring_rules);
        } else {
            *app.teams.write().unwrap() = teams;
        }
        team
    };
    teams_changed(app);
    Ok(Json(json!(team)))
}

async fn create_team(State(app): State<App>, headers: HeaderMap, Json(form): Json<TeamForm>) -> Api {
    admin(&app, &headers)?;
    save_team(&app, uuid::Uuid::new_v4().to_string(), form)
}

async fn update_team(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(form): Json<TeamForm>,
) -> Api {
    admin(&app, &headers)?;
    if !app.teams.read().unwrap().iter().any(|t| t.id == id) {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_not_found")));
    }
    save_team(&app, id, form)
}

async fn delete_team(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    admin(&app, &headers)?;
    {
        let db = app.db.lock().unwrap();
        let name = app.teams.read().unwrap().iter().find(|t| t.id == id).map(|t| t.name.clone());
        let Some(name) = name else { return Err((StatusCode::NOT_FOUND, i18n::en("err_not_found"))) };
        let (alarm_rules, monitoring) =
            (app.alarm_rules.read().unwrap().clone(), app.monitoring_rules.read().unwrap().clone());
        let mut used = alarm::team_used(&app.settings.read().unwrap(), &alarm_rules, &monitoring, &name);
        if used.is_none() {
            let integrations = store::integrations(&db).map_err(internal)?;
            used = alarm::team_used_now(&integrations, &store::open_incidents(&db).map_err(internal)?, &name);
        }
        if let Some(template) = templates::naming(&db, &name).map_err(internal)?.filter(|_| used.is_none()) {
            return Err((StatusCode::CONFLICT, format!("{}: {template}", i18n::en("err_team_in_template"))));
        }
        if let Some(place) = used {
            // Deleting it would leave an alarm or a message without recipients, or a rule that never applies.
            let (key, what) = match place {
                alarm::Place::Settings => ("err_team_in_alarm", None),
                alarm::Place::Offline => ("err_team_in_offline", None),
                alarm::Place::Rule(rule) => ("err_team_in_rule", Some(rule)),
                alarm::Place::Monitoring(rule) => ("err_team_in_monitoring_rule", Some(rule)),
                alarm::Place::Integration(name) => ("err_team_in_integration", Some(name)),
                alarm::Place::Message(title) => ("err_team_in_message", Some(title)),
            };
            let text = i18n::en(key);
            return Err((StatusCode::CONFLICT, what.map_or(text.clone(), |what| format!("{text}: {what}"))));
        }
        store::delete_team(&db, &id).map_err(internal)?;
        *app.teams.write().unwrap() = store::teams(&db).map_err(internal)?;
    }
    teams_changed(&app);
    ok()
}

// ---- integrations and rules (admin) ------------------------------------------------------

#[derive(Deserialize)]
struct NewIntegration {
    name: String,
    unmatched: Option<String>,
    delay_seconds: Option<i64>,
    #[serde(default)]
    targets: Vec<String>,
}

async fn list_integrations(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let db = app.db.lock().unwrap();
    let teams = app.teams.read().unwrap().clone();
    let integrations: Vec<Value> = store::integrations(&db)
        .map_err(internal)?
        .iter()
        .map(|i| {
            let mut v = json!(i);
            v["missing_teams"] = json!(alarm::missing_teams(i, &teams));
            v
        })
        .collect();
    Ok(Json(json!({"integrations": integrations})))
}

async fn create_integration(State(app): State<App>, headers: HeaderMap, Json(form): Json<NewIntegration>) -> Api {
    admin(&app, &headers)?;
    let name = clean(&form.name, 60);
    let unmatched = form.unmatched.unwrap_or_else(|| "draft".into());
    if name.is_empty() || !["draft", "publish", "ignore"].contains(&unmatched.as_str()) {
        return Err(bad("err_integration"));
    }
    let integration = Integration {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        unmatched,
        delay_seconds: form.delay_seconds.unwrap_or(0).clamp(0, 3600),
        targets: check_targets(&app, &form.targets)?,
        created_at: now(),
        last_seen: None,
        events: 0,
    };
    // The token is shown exactly once; only its SHA-256 is stored.
    let token = format!("sb_{}", random_token());
    let db = app.db.lock().unwrap();
    store::insert_integration(&db, &integration, &sha256_hex(&token)).map_err(internal)?;
    Ok(Json(json!({"integration": integration, "token": token})))
}

/// Fields left out keep their value, so a partial change never widens the recipients to everyone.
#[derive(Deserialize)]
struct IntegrationChange {
    name: Option<String>,
    unmatched: Option<String>,
    delay_seconds: Option<i64>,
    targets: Option<Vec<String>>,
}

/// Changes an integration without touching its token: the monitoring system keeps its URL.
async fn update_integration(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(form): Json<IntegrationChange>,
) -> Api {
    admin(&app, &headers)?;
    let targets = form.targets.map(|t| check_targets(&app, &t)).transpose()?;
    let db = app.db.lock().unwrap();
    let mut integration = store::integrations(&db)
        .map_err(internal)?
        .into_iter()
        .find(|i| i.id == id)
        .ok_or_else(|| (StatusCode::NOT_FOUND, i18n::en("err_not_found")))?;
    if let Some(name) = form.name {
        integration.name = clean(&name, 60);
    }
    if let Some(unmatched) = form.unmatched {
        integration.unmatched = unmatched;
    }
    if let Some(delay) = form.delay_seconds {
        integration.delay_seconds = delay.clamp(0, 3600);
    }
    if let Some(targets) = targets {
        integration.targets = targets;
    }
    if integration.name.is_empty() || !["draft", "publish", "ignore"].contains(&integration.unmatched.as_str()) {
        return Err(bad("err_integration"));
    }
    store::update_integration(&db, &integration).map_err(internal)?;
    Ok(Json(json!({"integration": integration})))
}

async fn delete_integration(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    admin(&app, &headers)?;
    let n = { store::delete_integration(&app.db.lock().unwrap(), &id) }.map_err(internal)?;
    if n == 0 {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_not_found")));
    }
    ok()
}

// ---- monitoring webhooks ----------------------------------------------------------------

#[derive(Deserialize)]
struct HookQuery {
    token: Option<String>,
}

/// Writes to the inbound log. A failure there never stops the alert: it is only logged.
pub(crate) fn log_inbound(app: &App, db: &Connection, entry: &inbound::New) {
    let (days, max) = {
        let s = app.settings.read().unwrap();
        (s.inbound_log_days, s.inbound_log_max)
    };
    if let Err(e) = inbound::record(db, days, max, entry) {
        warn!("inbound log: {e}");
    }
}

fn run_hook(app: &App, token: &str, body: &[u8]) -> Api {
    let denied = || (StatusCode::UNAUTHORIZED, "Unknown integration token".to_string());
    let db = app.db.lock().unwrap();
    let integration =
        if token.len() < 20 { None } else { store::integration_by_hash(&db, &sha256_hex(token)).map_err(internal)? };
    // Refused or not understood: in the log too (one entry per minute and reason, see inbound).
    let refused = |integration: Option<&Integration>, result, reason, format| {
        let (id, name) = integration.map(|i| (i.id.as_str(), i.name.as_str())).unwrap_or_default();
        let payload = inbound::clean_body(body, token);
        log_inbound(
            app,
            &db,
            &inbound::New {
                integration: id,
                integration_name: name,
                result,
                reason,
                format,
                event: None,
                decision: None,
                payload: &payload,
            },
        );
    };
    let Some(integration) = integration else {
        refused(None, "rejected", "token", "");
        return Err(denied());
    };
    // JSON, or flat XML from tools that can send nothing else (N-able N-central).
    let (payload, xml) = match Json::<Value>::from_bytes(body) {
        Ok(Json(v)) => (v, false),
        Err(_) => match hooks::xml_fields(body) {
            Some(v) => (v, true),
            None => {
                refused(Some(&integration), "rejected", "unreadable", "");
                return Err(bad("JSON body required"));
            }
        },
    };
    let format = if xml { "xml" } else { hooks::format_of(&payload) };
    let events = hooks::parse(&payload);
    if events.is_empty() {
        refused(Some(&integration), "unrecognized", "no_event", format);
    }
    let received = inbound::clean_json(&payload, token);
    let mut results: Vec<&str> = Vec::new();
    {
        let rules = app.monitoring_rules.read().unwrap().clone();
        for e in &events {
            let decision = hooks::apply(&db, &integration, &rules, e).map_err(internal)?;
            let outcome = decision.outcome;
            info!(integration = %integration.name, key = %e.key, problem = e.problem, outcome, "monitoring event");
            log_inbound(
                app,
                &db,
                &inbound::New {
                    integration: &integration.id,
                    integration_name: &integration.name,
                    result: decision.result,
                    reason: "",
                    format,
                    event: Some(e),
                    decision: Some(&decision),
                    payload: &received,
                },
            );
            results.push(outcome);
        }
        store::touch_integration(&db, &integration.id, events.len() as i64).map_err(internal)?;
    }
    drop(db);
    refresh(app);
    Ok(Json(json!({"ok": true, "events": results})))
}

// ---- inbound log --------------------------------------------------------------------------

#[derive(Deserialize, Default)]
struct InboundQuery {
    since: Option<i64>,
    integration: Option<String>,
    /// Results, separated by commas.
    result: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
}

async fn inbound_list(State(app): State<App>, headers: HeaderMap, Query(q): Query<InboundQuery>) -> Api {
    admin(&app, &headers)?;
    let filter = inbound::Filter {
        since: q.since.unwrap_or(0).max(0),
        integration: q.integration.filter(|i| !i.is_empty()),
        results: q.result.unwrap_or_default().split(',').filter(|r| !r.is_empty()).map(str::to_string).collect(),
        text: q.q.unwrap_or_default(),
        limit: q.limit.unwrap_or(200),
    };
    let (entries, seq) = { inbound::list(&app.db.lock().unwrap(), &filter) }.map_err(internal)?;
    let s = app.settings.read().unwrap().clone();
    Ok(Json(json!({"entries": entries, "seq": seq, "days": s.inbound_log_days, "max": s.inbound_log_max})))
}

async fn inbound_detail(State(app): State<App>, headers: HeaderMap, Path(id): Path<i64>) -> Api {
    admin(&app, &headers)?;
    let entry = { inbound::detail(&app.db.lock().unwrap(), id) }.map_err(internal)?;
    entry.map(Json).ok_or_else(|| (StatusCode::NOT_FOUND, i18n::en("err_not_found")))
}

async fn inbound_clear(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let deleted = { inbound::clear(&app.db.lock().unwrap()) }.map_err(internal)?;
    Ok(Json(json!({"deleted": deleted})))
}

async fn hook_header(State(app): State<App>, headers: HeaderMap, Query(q): Query<HookQuery>, body: Bytes) -> Api {
    let token = q.token.unwrap_or_else(|| bearer(&headers).to_string());
    run_hook(&app, &token, &body)
}
async fn hook_path(State(app): State<App>, Path(token): Path<String>, body: Bytes) -> Api {
    run_hook(&app, &token, &body)
}

// ---- startup ---------------------------------------------------------------------------

fn load_config() -> Config {
    let ad = env_bool("AD_ENABLED", false).then(|| ad::AdConfig {
        url: env_get("AD_URL", ""),
        bind_dn: env_get("AD_BIND_DN", ""),
        bind_password: env_get("AD_BIND_PASSWORD", ""),
        base_dn: env_get("AD_BASE_DN", ""),
        user_filter: env_get(
            "AD_USER_FILTER",
            "(&(objectCategory=person)(objectClass=user)(!(userAccountControl:1.2.840.113556.1.4.803:=2)))",
        ),
        admin_group: env_get("AD_ADMIN_GROUP", "Notiflag-Admins"),
        sync_seconds: env_num("AD_SYNC_SECONDS", 300u64).max(30),
    });
    let cfg = Config {
        admin_token: env_get("ADMIN_TOKEN", ""),
        client_token: env_get("CLIENT_TOKEN", ""),
        session_hours: env_num("ADMIN_SESSION_HOURS", 8i64).clamp(1, 24),
        retention_days: env_num("RETENTION_DAYS", 90i64).clamp(1, 3650),
        locales_dir: env_get("LOCALES_DIR", "/data/locales"),
        client_msi: env_get("CLIENT_MSI", ""),
        ad,
        uplink: hub_config(&env_get("HUB_URL", ""), &env_get("HUB_TOKEN", "")).unwrap_or_else(|e| entra::stop(e)),
        license: Some(env_get("LICENSE_KEY", "").trim().to_ascii_uppercase()).filter(|k| !k.is_empty()).map(|key| {
            license::LicenseConfig { key, url: env_get("LICENSE_URL", license::DEFAULT_URL).trim().to_string() }
        }),
        m365: m365::load_config(),
        entra: entra::load_config(),
        update_check: env_bool("UPDATE_CHECK", true).then(|| env_num("UPDATE_CHECK_HOURS", 6u64).clamp(1, 168)),
    };
    for (name, secret) in [("ADMIN_TOKEN", &cfg.admin_token), ("CLIENT_TOKEN", &cfg.client_token)] {
        if secret.len() < 32 || secret.contains("CHANGE_ME") {
            entra::stop(&format!("set a random {name} of at least 32 characters (openssl rand -hex 32)"));
        }
    }
    if cfg.admin_token == cfg.client_token {
        entra::stop("ADMIN_TOKEN and CLIENT_TOKEN must differ");
    }
    if let Some(adc) = &cfg.ad {
        if adc.url.is_empty()
            || adc.base_dn.is_empty()
            || adc.bind_password.is_empty()
            || adc.bind_password.contains("CHANGE_ME")
        {
            entra::stop("AD_ENABLED=yes needs AD_URL, AD_BIND_DN, AD_BIND_PASSWORD and AD_BASE_DN");
        }
    }
    cfg
}

/// Stored settings win; anything not stored yet falls back to the defaults.
fn initial_settings(conn: &Connection) -> Settings {
    let fallback = Settings::default();
    let mut merged = json!(fallback);
    if let (Some(target), Ok(Some(Value::Object(stored)))) = (merged.as_object_mut(), store::load_settings_raw(conn)) {
        for (key, value) in stored {
            target.insert(key, value);
        }
    }
    serde_json::from_value(merged).unwrap_or(fallback)
}

async fn directory_loop(app: App, adc: ad::AdConfig) {
    loop {
        let cfg = adc.clone();
        match tokio::task::spawn_blocking(move || ad::sync(&cfg)).await {
            Ok(Ok(dir)) => {
                info!("directory synced: {} users, {} groups", dir.users.len(), dir.groups.len());
                *app.directory.write().unwrap() = dir;
            }
            other => {
                let problem = match other {
                    Ok(Err(e)) => e,
                    _ => "sync task failed".to_string(),
                };
                warn!("directory sync failed: {problem}");
                app.directory.write().unwrap().last_error = Some(problem);
            }
        }
        tokio::time::sleep(Duration::from_secs(adc.sync_seconds)).await;
    }
}

async fn housekeeping_loop(app: App) {
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let result = {
            let db = app.db.lock().unwrap();
            let seen = take_seen(&db, &app.seen, None);
            reach::flush(&app, &db);
            store::record_clients(&db, &seen).and_then(|_| store::housekeeping(&db, app.cfg.retention_days)).and_then(
                |_| {
                    // The inbound log once a minute: after a change of the settings, at the latest then.
                    static TRIMMED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
                    let last = TRIMMED.load(std::sync::atomic::Ordering::Relaxed);
                    if now() - last >= 60 {
                        TRIMMED.store(now(), std::sync::atomic::Ordering::Relaxed);
                        let s = app.settings.read().unwrap();
                        inbound::trim(&db, s.inbound_log_days, s.inbound_log_max)?;
                    }
                    Ok(())
                },
            )
        };
        if let Err(e) = result {
            error!("housekeeping failed: {e}");
        }
        // Also picks up time-based changes: delayed starts, scheduled ends, expiring all-clears.
        refresh(&app);
        alarm::check_reach(&app);
    }
}

/// Starts the server (blocking). `ext` adds an add-on's routes, tables and UI.
pub fn start(ext: Option<Extension>) {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime").block_on(run(ext));
}

async fn ext_js(State(app): State<App>) -> Response {
    match app.ext.as_ref().map(|e| e.script).filter(|s| !s.is_empty()) {
        Some(script) => {
            ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], script)
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "No extension").into_response(),
    }
}

pub async fn run(ext: Option<Extension>) {
    // Before any text is used: the add-on's texts are part of English and every language.
    if let Some(e) = ext.as_ref().filter(|e| !e.locales.is_empty()) {
        i18n::add_builtin(e.locales);
    }
    let addr: SocketAddr = env_get("LISTEN_ADDR", "0.0.0.0:8080").parse().expect("LISTEN_ADDR");
    overdue::started(now());
    if env::args().any(|a| a == "--healthcheck") {
        let probe = SocketAddr::from(([127, 0, 0, 1], addr.port()));
        std::process::exit(if std::net::TcpStream::connect_timeout(&probe, Duration::from_secs(3)).is_ok() {
            0
        } else {
            1
        });
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = load_config();
    let conn = store::open_for(&database_path(), cfg.uplink.is_some()).expect("open database");
    if let Some(e) = ext.as_ref().filter(|e| !e.schema.is_empty()) {
        conn.execute_batch(e.schema).expect("extension schema");
    }
    // A database without settings is a new one: every start stores them.
    if store::load_settings_raw(&conn).expect("load settings").is_none() {
        templates::start(&conn).expect("store the first templates");
    }
    let settings = sanitize(initial_settings(&conn)).unwrap_or_default();
    store::save_settings(&conn, &settings).expect("store settings");
    let live = store::live_incidents(&conn, settings.resolved_seconds).expect("load incidents");
    let teams = store::teams(&conn).expect("load notification groups");
    let alarm_rules = store::alarm_rules(&conn).expect("load silent alarm rules");
    let monitoring_rules = store::rules(&conn).expect("load monitoring rules");
    let ad_cfg = cfg.ad.clone();
    let entra_snapshot = entra::load(&conn).expect("load Entra ID recipients");
    let delivered = reach::Delivered::load(&conn).expect("load where messages arrived");
    let entra_graph = cfg.entra.as_ref().map(|c| Arc::new(entra::connect(c)));
    i18n::init(&cfg.locales_dir);
    let app: App = Arc::new(Inner {
        cfg,
        db: Mutex::new(conn),
        settings: RwLock::new(settings),
        live: RwLock::new(Arc::new(live)),
        // Start from the clock so revisions stay unique across restarts.
        rev: watch::channel(now() as u64).0,
        directory: RwLock::new(ad::Directory::default()),
        sessions: Mutex::new(HashMap::new()),
        seen: Mutex::new(HashMap::new()),
        uplink: Mutex::new(uplink::UplinkState::default()),
        license: Mutex::new(license::LicenseState::default()),
        m365: Mutex::new(m365::M365State::default()),
        update: Mutex::new(update::UpdateState::default()),
        msi_version: Mutex::new(None),
        uplink_wake: Notify::new(),
        teams: RwLock::new(teams),
        alarm_rules: RwLock::new(Arc::new(alarm_rules)),
        monitoring_rules: RwLock::new(Arc::new(monitoring_rules)),
        sounds: RwLock::new(HashMap::new()),
        graph: entra_graph,
        entra: RwLock::new(entra_snapshot),
        identities: Mutex::new(entra::Identities::default()),
        entra_wake: Notify::new(),
        delivered: Mutex::new(delivered),
        ext,
    });
    if let Some(adc) = ad_cfg {
        tokio::spawn(directory_loop(app.clone(), adc));
    }
    sound::reload(&app).expect("load sounds");
    tokio::spawn(housekeeping_loop(app.clone()));
    tokio::spawn(backup::auto_loop(app.clone()));
    license::load(&app);
    tokio::spawn(license::license_loop(app.clone()));
    if let Some((url, token)) = app.cfg.uplink.clone() {
        tokio::spawn(uplink::uplink_loop(app.clone(), url, token));
    }
    if let Some(m) = app.cfg.m365.clone() {
        tokio::spawn(m365::m365_loop(app.clone(), m));
    }
    if let Some(graph) = app.graph.clone() {
        tokio::spawn(entra::sync_loop(app.clone(), graph));
    }
    if let (true, Some(hours)) = (app.update_check_enabled(), app.cfg.update_check) {
        tokio::spawn(update::update_loop(app.clone(), hours));
    }

    use rulesets::{Alarm, Monitoring};
    let mut router = Router::new()
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/ext.js", get(ext_js))
        .route("/health", get(|| async { "ok" }))
        .route("/api/meta", get(meta))
        .route("/api/logo", get(logo))
        .route("/api/locales/{name}", get(locale))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/client/state", get(client_state))
        .route("/api/client/bye", post(client_bye))
        .route("/api/admin/overdue", get(overdue_api))
        .route("/api/client/alarm", post(alarm::trigger))
        .route("/api/client/alarm/claim", post(alarm::claim_from_desktop))
        .route("/api/client/alarm/clear", post(alarm::clear_from_desktop))
        .route("/api/hooks", post(hook_header))
        .route("/api/hooks/{token}", post(hook_path))
        .route("/api/admin/incidents", get(list_incidents).post(create_incident))
        .route("/api/admin/incidents/{id}", put(edit::change).delete(delete_incident))
        .route("/api/admin/incidents/{id}/resolve", post(resolve_incident))
        .route("/api/admin/incidents/{id}/publish", post(publish_incident))
        .route("/api/admin/incidents/{id}/claim", post(alarm::claim_from_admin))
        .route("/api/admin/alarm/test", get(alarm::get_test_mode).post(alarm::set_test_mode))
        .route("/api/admin/alarm/test/raise", post(alarm::raise_test))
        .route(
            "/api/admin/alarm/rules",
            get(rulesets::list::<Alarm>).put(rulesets::replace::<Alarm>).post(rulesets::create::<Alarm>),
        )
        .route("/api/admin/alarm/rules/export", get(rulesets::export::<Alarm>).post(rulesets::export_some::<Alarm>))
        .route("/api/admin/alarm/rules/import", post(rulesets::import::<Alarm>))
        .route("/api/admin/alarm/rules/ai-template", get(ai_template::download::<Alarm>))
        .route("/api/admin/alarm/rules/move", post(rulesets::move_one::<Alarm>))
        .route("/api/admin/alarm/rules/arrange", post(rulesets::arrange_rules::<Alarm>))
        .route("/api/admin/alarm/rules/bulk", post(rulesets::bulk::<Alarm>))
        .route("/api/admin/alarm/rules/delete", post(rulesets::delete_many::<Alarm>))
        .route("/api/admin/alarm/rules/snapshots", get(rulesets::snapshots::<Alarm>))
        .route("/api/admin/alarm/rules/snapshots/{id}/restore", post(rulesets::restore::<Alarm>))
        .route("/api/admin/alarm/rules/{id}", put(rulesets::update::<Alarm>).delete(rulesets::delete_one::<Alarm>))
        .route("/api/admin/alarm/rule", get(alarm::which_rule))
        .route("/api/admin/settings", get(get_settings).put(put_settings))
        .route("/api/admin/logo", put(put_logo).delete(delete_logo))
        .route("/api/admin/locales", get(list_locales))
        .route("/api/admin/locales/{code}", put(put_locale).delete(delete_locale))
        .route("/api/admin/sounds", get(sound::list))
        .route("/api/admin/sounds/{kind}", put(sound::upload).delete(sound::remove))
        .route("/api/sounds/{kind}", get(sound::download))
        .route("/api/admin/targets", get(targets))
        .route("/api/admin/favourites", get(favourites::get).post(favourites::change))
        .route("/api/admin/targets/check", post(favourites::check))
        .route("/api/admin/templates", get(templates::get).post(templates::create))
        .route("/api/admin/templates/examples", post(templates::add))
        .route("/api/admin/templates/{id}", put(templates::update).delete(templates::remove))
        .route("/api/admin/templates/{id}/move", post(templates::shift))
        .route("/api/admin/reach", post(reach::ask))
        .route("/api/admin/teams", get(list_teams).post(create_team))
        .route("/api/admin/teams/{id}", put(update_team).delete(delete_team))
        .route("/api/admin/deploy", get(deploy))
        .route("/api/admin/client.msi", get(client_msi))
        .route("/api/admin/client.mst", get(client_mst))
        .route("/api/admin/client-package.zip", get(client_package))
        .route("/api/admin/integrations", get(list_integrations).post(create_integration))
        .route("/api/admin/inbound", get(inbound_list).delete(inbound_clear))
        .route("/api/admin/inbound/{id}", get(inbound_detail))
        .route("/api/admin/integrations/{id}", put(update_integration).delete(delete_integration))
        .route(
            "/api/admin/rules",
            get(rulesets::list::<Monitoring>).put(rulesets::replace::<Monitoring>).post(rulesets::create::<Monitoring>),
        )
        .route("/api/admin/rules/export", get(rulesets::export::<Monitoring>).post(rulesets::export_some::<Monitoring>))
        .route("/api/admin/rules/import", post(rulesets::import::<Monitoring>))
        .route("/api/admin/rules/ai-template", get(ai_template::download::<Monitoring>))
        .route("/api/admin/rules/move", post(rulesets::move_one::<Monitoring>))
        .route("/api/admin/rules/arrange", post(rulesets::arrange_rules::<Monitoring>))
        .route("/api/admin/rules/bulk", post(rulesets::bulk::<Monitoring>))
        .route("/api/admin/rules/delete", post(rulesets::delete_many::<Monitoring>))
        .route("/api/admin/rules/suggest", get(suggest::suggest))
        .route("/api/admin/rules/check", post(probe::check))
        .route("/api/admin/rules/trial", post(suggest::try_pattern))
        .route("/api/admin/rules/snapshots", get(rulesets::snapshots::<Monitoring>))
        .route("/api/admin/rules/snapshots/{id}/restore", post(rulesets::restore::<Monitoring>))
        .route("/api/admin/rules/{id}", put(rulesets::update::<Monitoring>).delete(rulesets::delete_one::<Monitoring>))
        .route("/api/admin/uplink", get(uplink::uplink_status))
        .route("/api/admin/license", get(license::license_status))
        .route("/api/admin/m365", get(m365::m365_status))
        .route("/api/admin/entra", get(entra::status))
        .route("/api/admin/entra/test", post(entra::test))
        .route("/api/admin/entra/search", get(entra::search))
        .route("/api/admin/entra/members", get(entra::members))
        .route("/api/admin/update", get(update::update_status))
        .route("/api/admin/computers", get(computers))
        .route("/api/admin/backups", get(backup::list_api).post(backup::create_api))
        .route("/api/admin/backups/{name}", delete(backup::delete_api))
        .route("/api/admin/backups/{name}/check", post(backup::check_stored))
        .route("/api/admin/backup/download", post(backup::download_api))
        .route("/api/admin/backup/check", post(backup::check_upload))
        .route("/api/admin/backup/restore", post(backup::restore_api));
    if let Some(add_routes) = app.ext.as_ref().map(|e| e.routes) {
        router = add_routes(router);
    }
    let router = router.with_state(app);

    tokio::spawn(async {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{signal, SignalKind};
            let mut term = signal(SignalKind::terminate()).expect("signal handler");
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
        }
        #[cfg(not(unix))]
        {
            let _ = tokio::signal::ctrl_c().await;
        }
        info!("shutting down");
        std::process::exit(0);
    });

    info!("notiflag-server {} listening on {addr}", VERSION);
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    axum::serve(listener, router).await.expect("serve");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn incident(targets: &[&str]) -> Incident {
        Incident {
            id: "1".into(),
            title: "t".into(),
            message: "m".into(),
            severity: "error".into(),
            targets: targets.iter().map(|s| s.to_string()).collect(),
            status: "active".into(),
            source: "manual".into(),
            ext_key: None,
            created_at: 0,
            starts_at: 0,
            ends_at: None,
            resolved_at: None,
            created_by: String::new(),
            approved_by: None,
            resolved_by: None,
            alarm: None,
        }
    }

    #[test]
    fn no_targets_means_everyone() {
        assert!(visible(&incident(&[]), "", "", None));
    }

    #[test]
    fn host_patterns_work_without_a_directory() {
        let i = incident(&["host:PC-ACC-*"]);
        assert!(visible(&i, "anna", "pc-acc-07", None));
        assert!(!visible(&i, "anna", "PC-HR-01", None));
        assert!(!visible(&i, "anna", "", None));
    }

    #[test]
    fn directory_targets_need_a_known_person() {
        let p = ad::Person {
            dn: "CN=Anna,OU=Finance,DC=example,DC=local".into(),
            groups: ["cn=finance,dc=example,dc=local".to_string()].into_iter().collect(),
            ..Default::default()
        };
        let group = incident(&["group:CN=Finance,DC=example,DC=local"]);
        assert!(visible(&group, "anna", "pc", Some(&p)));
        assert!(!visible(&group, "anna", "pc", None));
        let ou = incident(&["ou:OU=Finance,DC=example,DC=local"]);
        assert!(visible(&ou, "anna", "pc", Some(&p)));
        let user = incident(&["user:Anna", "host:srv-*"]);
        assert!(visible(&user, "anna", "pc", Some(&p)));
        assert!(!visible(&user, "bob", "pc", Some(&p)));
    }

    #[test]
    fn install_script_is_filled_in_and_guarded() {
        let (install, _, _) = install_scripts("https://status.example.com", "abc123");
        assert!(install.contains("SERVERURL=https://status.example.com CLIENTTOKEN=abc123 /qn"));
        assert!(install.contains("\r\n"));
        assert!(script_safe("https://status.example.com:8443"));
        assert!(!script_safe("https://x.example & calc"));
        assert!(!script_safe("https://x.example/%PATH%"));
    }

    fn desk<'a>(user: &'a str, computer: &'a str, person: Option<&'a ad::Person>) -> Desk<'a> {
        Desk { user, computer, person, ..Desk::default() }
    }

    #[test]
    fn notification_groups_combine_their_members() {
        let finance = store::Team {
            id: "1".into(),
            name: "Finance".into(),
            targets: vec!["host:PC-FIN-*".into(), "group:CN=Finance,DC=example,DC=local".into()],
            shared: false,
        };
        let i = incident(&["team:finance"]);
        assert!(visible_with(&i, &desk("anna", "pc-fin-03", None), std::slice::from_ref(&finance)));
        assert!(!visible_with(&i, &desk("anna", "pc-hr-01", None), std::slice::from_ref(&finance)));
        let p = ad::Person {
            dn: "CN=Bob,DC=example,DC=local".into(),
            groups: ["cn=finance,dc=example,dc=local".to_string()].into_iter().collect(),
            ..Default::default()
        };
        assert!(visible_with(&i, &desk("bob", "laptop-7", Some(&p)), std::slice::from_ref(&finance)));
        assert!(!visible_with(&incident(&["team:Unknown"]), &desk("anna", "pc-fin-03", None), &[finance]));
    }

    #[test]
    fn entra_and_directory_recipients_mix() {
        let sales = "11111111-0000-0000-0000-000000000001";
        let mut snap = entra::Snapshot::default();
        snap.members.insert(format!("entra-group:{sales}"), ["oid-anna".to_string()].into_iter().collect());
        let team = store::Team {
            id: "1".into(),
            name: "Sales".into(),
            targets: vec![format!("entra-group:{sales}"), "group:CN=Sales,DC=example,DC=local".into()],
            shared: false,
        };
        let i = incident(&["team:Sales"]);
        let anna = entra::Verified { oid: "oid-anna".into() };
        // Cloud-only user with a checked identity.
        let d = Desk { entra: Some(&anna), snapshot: Some(&snap), ..desk("anna", "pc-1", None) };
        assert!(visible_with(&i, &d, std::slice::from_ref(&team)));
        // Same user name, but no checked identity (old client or token missing): not reached.
        let d = Desk { snapshot: Some(&snap), ..desk("anna", "pc-1", None) };
        assert!(!visible_with(&i, &d, std::slice::from_ref(&team)));
        // Hybrid: the AD group still works without an Entra identity.
        let bob = ad::Person {
            dn: "CN=Bob,DC=example,DC=local".into(),
            groups: ["cn=sales,dc=example,dc=local".to_string()].into_iter().collect(),
            ..Default::default()
        };
        let d = Desk { snapshot: Some(&snap), ..desk("bob", "pc-2", Some(&bob)) };
        assert!(visible_with(&i, &d, std::slice::from_ref(&team)));
        // Messages to everyone and to computer names do not depend on Entra ID.
        let d = Desk { snapshot: Some(&snap), ..desk("carl", "pc-3", None) };
        assert!(visible_with(&incident(&[]), &d, &[]));
        assert!(visible_with(&incident(&["host:PC-*"]), &d, &[]));
    }

    /// A page from before an update saves what it knows; the newer settings stay.
    #[test]
    fn settings_missing_in_a_request_stay() {
        let checks = vec![store::OfflineCheck { name: "DC".into(), target: "dc01:445".into(), scope: "local".into() }];
        let current = Settings {
            offline_enabled: true,
            offline_quiet_away: false,
            offline_checks: checks.clone(),
            subtitle: "IT".into(),
            ..Settings::default()
        };
        let s = merge_settings(&current, json!({"name": "New", "subtitle": "", "alarm_rules": []})).unwrap();
        assert_eq!(s, Settings { name: "New".into(), subtitle: String::new(), ..current.clone() });
        // What is sent counts, an empty list too.
        assert!(merge_settings(&current, json!({"offline_checks": []})).unwrap().offline_checks.is_empty());
        for wrong in [json!([]), json!({"height_px": "tall"}), json!({"name": null})] {
            assert_eq!(merge_settings(&current, wrong).unwrap_err().0, StatusCode::UNPROCESSABLE_ENTITY);
        }
    }

    #[test]
    fn hub_needs_address_and_token() {
        let token = "sbh_0123456789abcdef0123";
        assert_eq!(hub_config("", " "), Ok(None));
        let set = Some(("https://hub.example.com".to_string(), token.to_string()));
        assert_eq!(hub_config("https://hub.example.com/ ", token), Ok(set));
        assert!(hub_config("https://hub.example.com", "").unwrap_err().contains("HUB_TOKEN is empty"));
        assert!(hub_config("", token).unwrap_err().contains("HUB_URL is empty"));
        assert!(hub_config("http://hub.example.com", token).unwrap_err().contains("https://"));
        assert!(hub_config("https://hub.example.com", "short").unwrap_err().contains("too short"));
    }

    #[test]
    fn settings_are_clamped() {
        let s =
            sanitize(Settings { height_px: 5, initial_height_px: 1, position: "left".into(), ..Settings::default() })
                .unwrap();
        assert_eq!((s.height_px, s.initial_height_px, s.position.as_str()), (24, 24, "top"));
        assert!(sanitize(Settings { color: "red".into(), ..Settings::default() }).is_err());
        let s = sanitize(Settings {
            alarm_hotkey: "strg+umschalt+ü".into(),
            alarm_cooldown_seconds: -5,
            ..Settings::default()
        })
        .unwrap();
        assert_eq!((s.alarm_hotkey.as_str(), s.alarm_cooldown_seconds), ("Ctrl+Shift+Ü", 0));
        assert!(sanitize(Settings { alarm_hotkey: "Ctrl+C".into(), ..Settings::default() }).is_err());
        assert!(!Settings::default().alarm_enabled, "silent alarm is off until switched on");
    }

    #[test]
    fn offline_message_is_limited() {
        let d = Settings::default();
        assert_eq!(
            (d.offline_enabled, d.offline_after_value, d.offline_after_unit.as_str(), d.offline_severity.as_str()),
            (false, 3, "minutes", "warning"),
            "off by default, 3 minutes, warning"
        );
        let with = |value: i64, unit: &str| {
            let s = sanitize(Settings { offline_after_value: value, offline_after_unit: unit.into(), ..d.clone() })
                .unwrap();
            (s.offline_after_value, s.offline_after_unit)
        };
        assert_eq!(with(0, "minutes"), (1, "minutes".into()));
        assert_eq!(with(61, "minutes"), (60, "minutes".into()));
        assert_eq!(with(1, "attempts"), (2, "attempts".into()));
        assert_eq!(with(500, "attempts"), (100, "attempts".into()));
        assert_eq!(with(30, "hours"), (30, "minutes".into()));
        let s = sanitize(Settings {
            offline_severity: "alarm".into(),
            offline_title: " Netz\nweg ".into(),
            offline_message: "x".repeat(2000),
            ..d.clone()
        })
        .unwrap();
        assert_eq!((s.offline_severity.as_str(), s.offline_title.as_str()), ("warning", "Netz weg"));
        assert_eq!(s.offline_message.chars().count(), 1500);
        assert!(d.offline_dismiss && d.offline_quiet_away && d.offline_off.is_empty(), "nothing gets in the way");
        let off = ["server_only", "nonsense", "dns", "dns"].map(String::from).to_vec();
        assert_eq!(sanitize(Settings { offline_off: off, ..d.clone() }).unwrap().offline_off, ["dns", "server_only"]);
        // Every language has standard texts for empty fields.
        assert!(!i18n::text("en", "offline_title_default").is_empty());
        assert!(i18n::text("de", "offline_message_default").contains("Statusserver"));
        // Honest standard texts: none says that IT already knows (a single computer without
        // network is news to IT), in any cause.
        for cause in ["", "_no_network", "_dns", "_local_network", "_internet"] {
            let de = i18n::text("de", &format!("offline{cause}_message_default"));
            let en = i18n::text("en", &format!("offline{cause}_message_default"));
            assert!(!de.is_empty() && !de.contains("informiert") && !de.contains("anrufen"), "{cause}: {de}");
            assert!(!en.is_empty() && !en.contains("knows") && !en.contains("call"), "{cause}: {en}");
        }
    }

    #[test]
    fn offline_check_targets() {
        for (raw, want) in [
            ("dc01.firma.local:445", Some("dc01.firma.local:445")),
            ("8.8.8.8:53", Some("8.8.8.8:53")),
            (" FS01:445 ", Some("fs01:445")),
            ("[2001:4860:4860::8888]:53", Some("[2001:4860:4860::8888]:53")),
            ("https://www.google.com", Some("https://www.google.com")),
            ("http://intranet/status?x=1", Some("http://intranet/status?x=1")),
            ("dc01", None),
            ("dc01:0", None),
            ("dc01:70000", None),
            ("-x:80", None),
            ("dc 01:445", None),
            ("ftp://example.com", None),
            ("https://", None),
            ("[nonsense]:53", None),
        ] {
            assert_eq!(offline_target(raw).as_deref(), want, "{raw}");
        }
        let check = |name: &str, target: &str| store::OfflineCheck {
            name: name.into(),
            target: target.into(),
            scope: "local".into(),
        };
        let s = sanitize(Settings {
            offline_checks: vec![check("", "8.8.8.8:53"), check("  ", " "), check("Fileserver", "fs01:445")],
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(s.offline_checks, vec![check("8.8.8.8:53", "8.8.8.8:53"), check("Fileserver", "fs01:445")]);
        // A target saved without scope is local; anything but "external" too.
        let mut old = check("DC", "dc01:445");
        old.scope = String::new();
        let mut odd = check("Web", "https://x.example");
        odd.scope = "outside".into();
        let mut external = check("DNS", "8.8.8.8:53");
        external.scope = "external".into();
        let s = sanitize(Settings { offline_checks: vec![old, odd, external], ..Settings::default() }).unwrap();
        assert_eq!(
            s.offline_checks.iter().map(|c| c.scope.as_str()).collect::<Vec<_>>(),
            ["local", "local", "external"]
        );
        let six = vec![check("a", "a:1"); 6];
        assert!(sanitize(Settings { offline_checks: six, ..Settings::default() }).is_err());
        assert!(sanitize(Settings { offline_checks: vec![check("x", "nur-ein-name")], ..Settings::default() }).is_err());
    }

    #[test]
    fn offline_admins_like_message_recipients() {
        let admins = vec!["group:cn=it,dc=firma".to_string(), "team:Bereitschaft".into()];
        let teams = vec![store::Team {
            id: "1".into(),
            name: "Bereitschaft".into(),
            targets: vec!["host:ADM-*".into(), "user:chef".into()],
            shared: false,
        }];
        let it = ad::Person {
            dn: "cn=anna,ou=it,dc=firma".into(),
            groups: ["cn=it,dc=firma".into()].into(),
            ..Default::default()
        };
        let other = ad::Person { dn: "cn=ben,ou=buero,dc=firma".into(), ..Default::default() };
        let desk =
            |user: &'static str, computer: &'static str, person| Desk { user, computer, person, ..Desk::default() };
        let p_it = Some(&it);
        let p_other = Some(&other);
        assert!(matches_any(&admins, &desk("anna", "PC1", p_it), &teams), "member of the group");
        assert!(!matches_any(&admins, &desk("ben", "PC2", p_other), &teams), "somebody else");
        assert!(matches_any(&admins, &desk("ben", "ADM-07", p_other), &teams), "an admin computer via the group");
        assert!(matches_any(&admins, &desk("chef", "PC3", p_other), &teams), "a user via the group");
        assert!(!matches_any(&[], &desk("anna", "PC1", p_it), &teams), "no recipients: nobody");
    }
}
