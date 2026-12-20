//! Backups of the database, from the web interface.
//!
//! - A backup is a ZIP with `manifest.json` (product, version, time, checksum) and
//!   `notiflag.sqlite`, a consistent snapshot taken while the server runs (`VACUUM INTO`).
//! - Whatever leaves the server is encrypted with a password: AES-256-GCM in chunks, the key
//!   derived by PBKDF2-HMAC-SHA256. There is no download without a password.
//! - Automatic backups go once a day into `BACKUP_DIR` (default: `backups` next to the database);
//!   the newest `backup_keep` are kept. They lie unencrypted next to the database, which is not
//!   encrypted either.
//! - Restoring goes in two steps: check (an upload or a stored backup) shows what the backup
//!   holds, restore replaces the data. The state before is saved first, then the backup is copied
//!   into the running connection, brought to the current layout and loaded; no restart.
//! - The secrets in `.env` (tokens, passwords, keys) are never part of a backup.

use crate::{actor, bad, internal, random_token, store, zip, Api, App, HttpError, VERSION};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::Engine;
use ring::{
    aead, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};
use tracing::{error, info, warn};

/// First bytes of an encrypted backup.
const MAGIC: &[u8; 16] = b"NOTIFLAG BACKUP\0";
const FORMAT: u8 = 1;
const KDF_PBKDF2_SHA256: u8 = 1;
/// PBKDF2 rounds for new backups (OWASP recommendation for PBKDF2-HMAC-SHA256).
const ITERATIONS: u32 = 600_000;
/// Rounds accepted when reading: fewer would make guessing cheap, more would let a file keep
/// the server busy.
const MIN_ITERATIONS: u32 = 100_000;
const MAX_ITERATIONS: u32 = 10_000_000;
const CHUNK: usize = 1 << 20;
const HEADER_LEN: usize = 16 + 1 + 1 + 4 + 16 + 7 + 4;
const TAG_LEN: usize = 16;
pub const MIN_PASSWORD: usize = 10;
const MAX_PASSWORD: usize = 1024;
/// Format of the manifest inside the ZIP.
const MANIFEST_FORMAT: &str = "notiflag-backup";
const MANIFEST_VERSION: u32 = 1;
const DATABASE_FILE: &str = "notiflag.sqlite";
/// Backups taken before a restore that are kept.
const KEEP_BEFORE_RESTORE: usize = 5;
/// How long a checked backup waits for "Restore".
const PENDING_SECONDS: i64 = 30 * 60;
/// Automatic backup when the newest one is older than this (a day, with some slack).
const AUTO_AFTER: Duration = Duration::from_secs(23 * 3600 + 30 * 60);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Manifest {
    pub format: String,
    pub format_version: u32,
    /// `notiflag`, or the add-on's name (`hub`).
    pub product: String,
    pub version: String,
    pub created_at: i64,
    /// Name of the installation (settings), to tell backups apart.
    pub name: String,
    /// `auto`, `manual`, `before-restore` or `download`.
    pub kind: String,
    pub size: u64,
    pub sha256: String,
}

/// Where a stored backup came from; part of its file name.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Auto,
    Manual,
    BeforeRestore,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Auto => "auto",
            Kind::Manual => "manual",
            Kind::BeforeRestore => "before-restore",
        }
    }
    fn of(word: &str) -> Option<Kind> {
        [Kind::Auto, Kind::Manual, Kind::BeforeRestore].into_iter().find(|k| k.word() == word)
    }
}

// ---- encryption ---------------------------------------------------------------------------

fn derive_key(password: &str, salt: &[u8], iterations: u32) -> aead::LessSafeKey {
    let mut key = [0u8; 32];
    let rounds = NonZeroU32::new(iterations).expect("rounds");
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, rounds, salt, password.as_bytes(), &mut key);
    aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, &key).expect("key length"))
}

/// Nonce of chunk `index`: the file's random prefix, the counter and whether it is the last
/// chunk (so that cutting the file short is noticed).
fn nonce(prefix: &[u8], index: u32, last: bool) -> aead::Nonce {
    let mut n = [0u8; 12];
    n[..7].copy_from_slice(prefix);
    n[7..11].copy_from_slice(&index.to_be_bytes());
    n[11] = last as u8;
    aead::Nonce::assume_unique_for_key(n)
}

pub fn encrypt(plain: &[u8], password: &str) -> Vec<u8> {
    encrypt_with(plain, password, ITERATIONS)
}

fn encrypt_with(plain: &[u8], password: &str, iterations: u32) -> Vec<u8> {
    let rng = SystemRandom::new();
    let mut random = [0u8; 16 + 7];
    rng.fill(&mut random).expect("system random");
    let (salt, prefix) = random.split_at(16);
    let mut out = Vec::with_capacity(HEADER_LEN + plain.len() + (plain.len() / CHUNK + 1) * TAG_LEN);
    out.extend_from_slice(MAGIC);
    out.push(FORMAT);
    out.push(KDF_PBKDF2_SHA256);
    out.extend_from_slice(&iterations.to_be_bytes());
    out.extend_from_slice(salt);
    out.extend_from_slice(prefix);
    out.extend_from_slice(&(CHUNK as u32).to_be_bytes());
    let header = out.clone();
    let key = derive_key(password, salt, iterations);
    let chunks: Vec<&[u8]> = if plain.is_empty() { vec![&[]] } else { plain.chunks(CHUNK).collect() };
    let mut buf = Vec::with_capacity(CHUNK + TAG_LEN);
    for (i, chunk) in chunks.iter().enumerate() {
        buf.clear();
        buf.extend_from_slice(chunk);
        let n = nonce(prefix, i as u32, i + 1 == chunks.len());
        key.seal_in_place_append_tag(n, aead::Aad::from(&header[..]), &mut buf).expect("seal");
        out.extend_from_slice(&buf);
    }
    out
}

pub fn is_encrypted(data: &[u8]) -> bool {
    data.starts_with(MAGIC)
}

/// The content of an encrypted backup. `err_backup_password` for a wrong password and for a
/// changed or shortened file alike: they cannot be told apart.
pub fn decrypt(data: &[u8], password: &str) -> Result<Vec<u8>, HttpError> {
    if data.len() < HEADER_LEN + TAG_LEN || !is_encrypted(data) {
        return Err(bad("err_backup_format"));
    }
    let header = &data[..HEADER_LEN];
    if header[16] != FORMAT || header[17] != KDF_PBKDF2_SHA256 {
        return Err(bad("err_backup_format"));
    }
    let iterations = u32::from_be_bytes(header[18..22].try_into().unwrap());
    let chunk = u32::from_be_bytes(header[45..49].try_into().unwrap()) as usize;
    if !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&iterations) || chunk == 0 || chunk > 16 * CHUNK {
        return Err(bad("err_backup_format"));
    }
    let (salt, prefix) = (&header[22..38], &header[38..45]);
    let key = derive_key(password, salt, iterations);
    let mut rest = &data[HEADER_LEN..];
    let mut out = Vec::with_capacity(rest.len());
    let mut buf = Vec::with_capacity(chunk + TAG_LEN);
    let mut index: u32 = 0;
    loop {
        let take = rest.len().min(chunk + TAG_LEN);
        let last = take == rest.len();
        if take < TAG_LEN {
            return Err(bad("err_backup_password"));
        }
        buf.clear();
        buf.extend_from_slice(&rest[..take]);
        let plain = key
            .open_in_place(nonce(prefix, index, last), aead::Aad::from(header), &mut buf)
            .map_err(|_| bad("err_backup_password"))?;
        out.extend_from_slice(plain);
        rest = &rest[take..];
        if last {
            return Ok(out);
        }
        index = index.checked_add(1).ok_or_else(|| bad("err_backup_format"))?;
    }
}

// ---- snapshot and archive -------------------------------------------------------------------

/// Folder of the stored backups.
pub fn dir() -> PathBuf {
    match std::env::var("BACKUP_DIR").ok().filter(|v| !v.trim().is_empty()) {
        Some(d) => PathBuf::from(d.trim()),
        None => {
            let db = PathBuf::from(crate::database_path());
            db.parent().map(|p| p.to_path_buf()).unwrap_or_default().join("backups")
        }
    }
}

/// Largest upload for a restore (`BACKUP_MAX_MB`, default 512).
pub fn max_upload() -> usize {
    crate::env_num("BACKUP_MAX_MB", 512usize).clamp(1, 4000) * 1024 * 1024
}

fn product(app: &App) -> &'static str {
    app.ext.as_ref().map(|e| e.name).unwrap_or("notiflag")
}

/// `2026-12-20-021503` in UTC, for file names.
fn stamp(ts: i64) -> String {
    let (days, secs) = (ts.div_euclid(86_400), ts.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    format!("{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// A consistent copy of the open database, as file content.
fn snapshot(db: &Connection, dir: &std::path::Path) -> Result<Vec<u8>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let tmp = dir.join(format!(".snapshot-{}.sqlite", random_token()));
    let path = tmp.to_str().ok_or("backup folder is not valid UTF-8")?.to_string();
    let result = db.execute("VACUUM INTO ?1", [&path]).map_err(|e| format!("snapshot failed: {e}"));
    let data = result.and_then(|_| std::fs::read(&tmp).map_err(|e| format!("cannot read snapshot: {e}")));
    let _ = std::fs::remove_file(&tmp);
    data
}

fn archive(app: &App, kind: &str) -> Result<(Manifest, Vec<u8>), String> {
    let data = { snapshot(&app.db.lock().unwrap(), &dir())? };
    let manifest = Manifest {
        format: MANIFEST_FORMAT.into(),
        format_version: MANIFEST_VERSION,
        product: product(app).into(),
        version: VERSION.into(),
        created_at: store::now(),
        name: app.settings.read().unwrap().name.clone(),
        kind: kind.into(),
        size: data.len() as u64,
        sha256: hex(&Sha256::digest(&data)),
    };
    let text = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    Ok((manifest.clone(), zip::archive(&[("manifest.json", &text), (DATABASE_FILE, &data)])))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Version numbers for comparing: `0.12.1-dev` → (0, 12, 1).
fn version_number(v: &str) -> (u64, u64, u64) {
    let mut parts = v.split(['.', '-', '+']).map(|p| p.parse::<u64>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

/// The manifest and database of a backup ZIP, checked against this server.
pub fn unpack<'a>(data: &'a [u8], product: &str) -> Result<(Manifest, &'a [u8]), HttpError> {
    let files = zip::read(data).ok_or_else(|| bad("err_backup_format"))?;
    let find = |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, c)| *c);
    let manifest: Manifest = find("manifest.json")
        .and_then(|m| serde_json::from_slice(m).ok())
        .filter(|m: &Manifest| m.format == MANIFEST_FORMAT)
        .ok_or_else(|| bad("err_backup_format"))?;
    if manifest.format_version > MANIFEST_VERSION || version_number(&manifest.version) > version_number(VERSION) {
        return Err(bad("err_backup_newer"));
    }
    if manifest.product != product {
        return Err(bad("err_backup_product"));
    }
    let db = find(DATABASE_FILE).ok_or_else(|| bad("err_backup_format"))?;
    if db.len() as u64 != manifest.size || hex(&Sha256::digest(db)) != manifest.sha256 {
        return Err(bad("err_backup_damaged"));
    }
    Ok((manifest, db))
}

/// Tables counted in the preview, where they exist.
const COUNTED: &[&str] = &["incidents", "alarm_rules", "rules", "integrations", "teams", "clients", "customers"];

fn counts(conn: &Connection) -> rusqlite::Result<Value> {
    let mut out = serde_json::Map::new();
    for table in COUNTED {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [table],
            |r| r.get(0),
        )?;
        if exists {
            let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
            out.insert(table.to_string(), json!(n));
        }
    }
    Ok(Value::Object(out))
}

/// Opens a database file read-only and checks that it is a whole Notiflag database.
fn inspect(path: &std::path::Path) -> Result<Value, HttpError> {
    let damaged = |_| bad("err_backup_damaged");
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(damaged)?;
    let check: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(damaged)?;
    let tables: i64 = conn
        .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('incidents','kv')", [], |r| {
            r.get(0)
        })
        .map_err(damaged)?;
    if check != "ok" {
        return Err(bad("err_backup_damaged"));
    }
    if tables != 2 {
        return Err(bad("err_backup_format"));
    }
    counts(&conn).map_err(damaged)
}

// ---- stored backups -------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct Stored {
    pub name: String,
    pub kind: &'static str,
    pub size: u64,
    pub created_at: i64,
}

/// `notiflag-<kind>-<stamp>.zip`; anything else in the folder is left alone.
fn parse_name(name: &str) -> Option<Kind> {
    let rest = name.strip_prefix("notiflag-")?.strip_suffix(".zip")?;
    // The stamp: 2026-12-20-010503, dashes at fixed places.
    let cut = rest.len().checked_sub(18)?;
    let (kind, when) = (rest.get(..cut)?, rest.get(cut..)?.strip_prefix('-')?);
    let fits = when.len() == 17
        && when.bytes().enumerate().all(|(i, b)| if [4, 7, 10].contains(&i) { b == b'-' } else { b.is_ascii_digit() });
    fits.then_some(())?;
    Kind::of(kind)
}

pub fn list() -> Vec<Stored> {
    let mut files: Vec<Stored> = std::fs::read_dir(dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let kind = parse_name(&name)?;
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let created_at = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
            Some(Stored { name, kind: kind.word(), size: meta.len(), created_at })
        })
        .collect();
    files.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.name.cmp(&a.name)));
    files
}

/// Saves a backup into the folder and returns it.
pub fn save(app: &App, kind: Kind) -> Result<Stored, String> {
    let (manifest, data) = archive(app, kind.word())?;
    let folder = dir();
    let mut name = format!("notiflag-{}-{}.zip", kind.word(), stamp(manifest.created_at));
    // Two in the same second: wait for the next name rather than overwrite.
    while folder.join(&name).exists() {
        std::thread::sleep(Duration::from_millis(200));
        name = format!("notiflag-{}-{}.zip", kind.word(), stamp(store::now()));
    }
    let tmp = folder.join(format!(".{name}.part"));
    std::fs::write(&tmp, &data)
        .and_then(|_| std::fs::rename(&tmp, folder.join(&name)))
        .map_err(|e| format!("cannot write {}: {e}", folder.join(&name).display()))?;
    Ok(Stored { name, kind: kind.word(), size: data.len() as u64, created_at: manifest.created_at })
}

/// Deletes the oldest backups of a kind beyond `keep`.
fn prune(kind: Kind, keep: usize) {
    for old in list().into_iter().filter(|f| f.kind == kind.word()).skip(keep) {
        match std::fs::remove_file(dir().join(&old.name)) {
            Ok(()) => info!("backup {} deleted (keeping {keep})", old.name),
            Err(e) => warn!("could not delete backup {}: {e}", old.name),
        }
    }
}

fn read_stored(name: &str) -> Result<Vec<u8>, HttpError> {
    parse_name(name).ok_or_else(|| (StatusCode::NOT_FOUND, crate::i18n::en("err_backup_name")))?;
    std::fs::read(dir().join(name)).map_err(|_| (StatusCode::NOT_FOUND, crate::i18n::en("err_backup_name")))
}

/// Once a day, when automatic backups are on; also clears what an interrupted check left.
fn auto_once(app: &App) {
    forget_stale();
    let keep = app.settings.read().unwrap().backup_keep;
    if keep > 0 {
        let newest = list().into_iter().filter(|f| f.kind == Kind::Auto.word()).map(|f| f.created_at).max();
        let due = newest.is_none_or(|t| store::now() - t >= AUTO_AFTER.as_secs() as i64);
        if due {
            match save(app, Kind::Auto) {
                Ok(f) => info!("automatic backup {} ({} bytes)", f.name, f.size),
                Err(e) => error!("automatic backup failed: {e}"),
            }
        }
        prune(Kind::Auto, keep as usize);
    }
    prune(Kind::BeforeRestore, KEEP_BEFORE_RESTORE);
}

pub async fn auto_loop(app: App) {
    // Leftovers of a check or snapshot interrupted by a restart.
    if let Ok(entries) = std::fs::read_dir(dir()) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(".pending-") || name.starts_with(".snapshot-") || name.ends_with(".part") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    // Not in the middle of starting up.
    tokio::time::sleep(Duration::from_secs(15)).await;
    loop {
        let a = app.clone();
        let _ = tokio::task::spawn_blocking(move || auto_once(&a)).await;
        tokio::time::sleep(Duration::from_secs(600)).await;
    }
}

// ---- checked backups waiting for "Restore" ----------------------------------------------------

struct Pending {
    path: PathBuf,
    expires: i64,
    manifest: Manifest,
}

static PENDING: Mutex<Option<HashMap<String, Pending>>> = Mutex::new(None);
static RESTORING: AtomicBool = AtomicBool::new(false);

fn forget_stale() {
    let t = store::now();
    let mut pending = PENDING.lock().unwrap();
    pending.get_or_insert_with(HashMap::new).retain(|_, p| {
        let keep = p.expires > t;
        if !keep {
            let _ = std::fs::remove_file(&p.path);
        }
        keep
    });
}

/// Checks a backup and keeps its database until "Restore" or for half an hour.
fn check(app: &App, zip_data: &[u8]) -> Result<Value, HttpError> {
    forget_stale();
    let (manifest, db) = unpack(zip_data, product(app))?;
    let folder = dir();
    let token = random_token();
    let path = folder.join(format!(".pending-{token}.sqlite"));
    std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&path, db)).map_err(|e| {
        error!("cannot keep the checked backup in {}: {e}", folder.display());
        bad("err_backup_dir")
    })?;
    let backup_counts = match inspect(&path) {
        Ok(c) => c,
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
    };
    let current = { counts(&app.db.lock().unwrap()) }.map_err(internal)?;
    let expires = store::now() + PENDING_SECONDS;
    PENDING
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(token.clone(), Pending { path, expires, manifest: manifest.clone() });
    Ok(json!({
        "token": token, "expires": expires,
        "backup": {"product": manifest.product, "version": manifest.version, "created_at": manifest.created_at,
                   "name": manifest.name, "kind": manifest.kind, "size": manifest.size},
        "counts": backup_counts, "current": current,
    }))
}

fn password_header(headers: &HeaderMap) -> Result<Option<String>, HttpError> {
    let Some(v) = headers.get("x-backup-password") else { return Ok(None) };
    let bytes =
        base64::engine::general_purpose::STANDARD.decode(v.as_bytes()).map_err(|_| bad("err_backup_password"))?;
    String::from_utf8(bytes).map(Some).map_err(|_| bad("err_backup_password"))
}

// ---- API -----------------------------------------------------------------------------------

/// GET /api/admin/backups
pub async fn list_api(State(app): State<App>, headers: HeaderMap) -> Api {
    actor(&app, &headers)?;
    let keep = app.settings.read().unwrap().backup_keep;
    let files = tokio::task::spawn_blocking(list).await.map_err(internal)?;
    Ok(Json(json!({
        "files": files, "keep": keep, "dir": dir().display().to_string(),
        "max_mb": max_upload() / 1024 / 1024, "min_password": MIN_PASSWORD,
    })))
}

/// POST /api/admin/backups: a backup on the server, now.
pub async fn create_api(State(app): State<App>, headers: HeaderMap) -> Api {
    let who = actor(&app, &headers)?;
    let a = app.clone();
    let file = tokio::task::spawn_blocking(move || save(&a, Kind::Manual)).await.map_err(internal)?.map_err(|e| {
        error!("backup failed: {e}");
        bad("err_backup_dir")
    })?;
    info!("backup {} saved on the server by {who}", file.name);
    prune(Kind::BeforeRestore, KEEP_BEFORE_RESTORE);
    Ok(Json(json!({ "file": file })))
}

/// DELETE /api/admin/backups/{name}
pub async fn delete_api(State(app): State<App>, headers: HeaderMap, Path(name): Path<String>) -> Api {
    let who = actor(&app, &headers)?;
    read_stored(&name)?;
    std::fs::remove_file(dir().join(&name)).map_err(internal)?;
    info!("backup {name} deleted by {who}");
    crate::ok()
}

#[derive(Deserialize)]
pub struct DownloadForm {
    #[serde(default)]
    password: String,
    /// A stored backup; without it, the database as it is now.
    #[serde(default)]
    name: Option<String>,
}

/// POST /api/admin/backup/download: always encrypted with the password given.
pub async fn download_api(State(app): State<App>, headers: HeaderMap, Json(form): Json<DownloadForm>) -> Response {
    match download(app, headers, form).await {
        Ok(r) => r,
        Err(e) => e.into_response(),
    }
}

async fn download(app: App, headers: HeaderMap, form: DownloadForm) -> Result<Response, HttpError> {
    let who = actor(&app, &headers)?;
    let length = form.password.chars().count();
    if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&length) {
        return Err(bad("err_backup_password_short"));
    }
    let a = app.clone();
    let (name, password) = (form.name.clone(), form.password);
    let (label, data) = tokio::task::spawn_blocking(move || -> Result<(String, Vec<u8>), HttpError> {
        let (created, zip_data) = match &name {
            Some(n) => {
                let data = read_stored(n)?;
                let (m, _) = unpack(&data, product(&a))?;
                (m.created_at, data)
            }
            None => {
                let (m, data) = archive(&a, "download").map_err(|e| {
                    error!("backup failed: {e}");
                    bad("err_backup_dir")
                })?;
                (m.created_at, data)
            }
        };
        Ok((stamp(created), encrypt(&zip_data, &password)))
    })
    .await
    .map_err(internal)??;
    match &form.name {
        Some(n) => info!("backup {n} downloaded by {who}"),
        None => info!("backup downloaded by {who}"),
    }
    let file = format!("{}-backup-{label}.nfbackup", product(&app));
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{file}\"")),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        data,
    )
        .into_response())
}

/// POST /api/admin/backup/check: an uploaded backup, the password in `X-Backup-Password`
/// (Base64 of its UTF-8). An unencrypted ZIP from the backup folder needs none. The body is read
/// only after the sign-in is checked, and at most `BACKUP_MAX_MB` of it.
pub async fn check_upload(State(app): State<App>, headers: HeaderMap, body: Body) -> Api {
    actor(&app, &headers)?;
    let password = password_header(&headers)?;
    let body = axum::body::to_bytes(body, max_upload())
        .await
        .map_err(|_| (StatusCode::PAYLOAD_TOO_LARGE, crate::i18n::en("err_backup_too_large")))?;
    let a = app.clone();
    tokio::task::spawn_blocking(move || {
        if is_encrypted(&body) {
            let password = password.filter(|p| !p.is_empty()).ok_or_else(|| bad("err_backup_password_needed"))?;
            check(&a, &decrypt(&body, &password)?)
        } else {
            check(&a, &body)
        }
    })
    .await
    .map_err(internal)?
    .map(Json)
}

/// POST /api/admin/backups/{name}/check: a backup from the folder.
pub async fn check_stored(State(app): State<App>, headers: HeaderMap, Path(name): Path<String>) -> Api {
    actor(&app, &headers)?;
    let a = app.clone();
    tokio::task::spawn_blocking(move || check(&a, &read_stored(&name)?)).await.map_err(internal)?.map(Json)
}

#[derive(Deserialize)]
pub struct RestoreForm {
    token: String,
}

/// POST /api/admin/backup/restore: replaces all data with the checked backup.
pub async fn restore_api(State(app): State<App>, headers: HeaderMap, Json(form): Json<RestoreForm>) -> Api {
    let who = actor(&app, &headers)?;
    let pending = PENDING.lock().unwrap().get_or_insert_with(HashMap::new).remove(&form.token);
    let pending = pending
        .filter(|p| p.expires > store::now() && p.path.exists())
        .ok_or_else(|| (StatusCode::CONFLICT, crate::i18n::en("err_backup_expired")))?;
    if RESTORING.swap(true, Ordering::SeqCst) {
        PENDING.lock().unwrap().get_or_insert_with(HashMap::new).insert(form.token, pending);
        return Err((StatusCode::CONFLICT, crate::i18n::en("err_backup_busy")));
    }
    let a = app.clone();
    let result = tokio::task::spawn_blocking(move || restore(&a, &pending, &who)).await;
    RESTORING.store(false, Ordering::SeqCst);
    result.map_err(internal)?.map(Json)
}

fn restore(app: &App, pending: &Pending, who: &str) -> Result<Value, HttpError> {
    let saved = save(app, Kind::BeforeRestore).map_err(|e| {
        error!("restore stopped, the current state could not be saved: {e}");
        bad("err_backup_dir")
    })?;
    let copied = (|| -> rusqlite::Result<()> {
        let src = Connection::open_with_flags(&pending.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut db = app.db.lock().unwrap();
        {
            let b = rusqlite::backup::Backup::new(&src, &mut db)?;
            b.run_to_completion(4096, Duration::ZERO, None)?;
        }
        db.query_row("PRAGMA journal_mode=WAL", [], |_| Ok(()))?;
        store::migrate(&mut db, app.cfg.uplink.is_some())?;
        if let Some(e) = app.ext.as_ref().filter(|e| !e.schema.is_empty()) {
            db.execute_batch(e.schema)?;
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&pending.path);
    if let Err(e) = copied {
        error!("restore failed: {e}; the state before is in {}", saved.name);
        return Err(internal(e));
    }
    crate::reload_after_restore(app)?;
    let m = &pending.manifest;
    info!(
        "database restored by {who} from a backup of {} (version {}, {}); the state before is in {}",
        stamp(m.created_at),
        m.version,
        m.kind,
        saved.name
    );
    Ok(json!({"restored": true, "saved": saved, "backup": {"created_at": m.created_at, "version": m.version}}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAST: u32 = MIN_ITERATIONS;

    /// A new random password per test: no fixed secret in the code (CodeQL flags those).
    fn password() -> String {
        crate::random_token()
    }

    #[test]
    fn encryption_round_trip() {
        for size in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 3 * CHUNK + 17] {
            let plain: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
            let pw = password();
            let sealed = encrypt_with(&plain, &pw, FAST);
            assert!(is_encrypted(&sealed));
            assert_eq!(decrypt(&sealed, &pw).unwrap(), plain, "size {size}");
        }
    }

    #[test]
    fn wrong_password_changed_or_short_file() {
        let plain = vec![7u8; CHUNK + 100];
        let pw = password();
        let sealed = encrypt_with(&plain, &pw, FAST);
        let wrong = |data: &[u8]| decrypt(data, &pw).unwrap_err().1;
        assert_eq!(decrypt(&sealed, &password()).unwrap_err().1, crate::i18n::en("err_backup_password"));
        let mut changed = sealed.clone();
        changed[HEADER_LEN + 5] ^= 1;
        assert_eq!(wrong(&changed), crate::i18n::en("err_backup_password"));
        // Cut after the first chunk: that chunk is not marked as the last one.
        assert_eq!(wrong(&sealed[..HEADER_LEN + CHUNK + TAG_LEN]), crate::i18n::en("err_backup_password"));
        // The header is authenticated too.
        let mut header = sealed.clone();
        header[30] ^= 1;
        assert_eq!(wrong(&header), crate::i18n::en("err_backup_password"));
        // Too few rounds are refused before any work.
        let weak = encrypt_with(b"x", &pw, 1000);
        assert_eq!(wrong(&weak), crate::i18n::en("err_backup_format"));
        // A file that is not encrypted (random text, so that no fixed bytes end up as the salt).
        assert_eq!(wrong(password().repeat(4).as_bytes()), crate::i18n::en("err_backup_format"));
    }

    #[test]
    fn file_names() {
        assert_eq!(stamp(0), "1970-01-01-000000");
        assert_eq!(stamp(1_797_727_503), "2026-12-20-004503");
        assert_eq!(stamp(951_825_600), "2000-02-29-120000");
        assert_eq!(parse_name("notiflag-auto-2026-12-20-010503.zip"), Some(Kind::Auto));
        assert_eq!(parse_name("notiflag-before-restore-2026-12-20-010503.zip"), Some(Kind::BeforeRestore));
        assert_eq!(parse_name("notiflag-manual-2026-12-20-010503.zip"), Some(Kind::Manual));
        for bad in [
            "notiflag-auto-2026-12-20.zip",
            "notiflag-other-2026-12-20-010503.zip",
            "../notiflag-auto-2026-12-20-010503.zip",
            "notiflag-auto-2026-12-20-010503.zip.part",
            "notiflag-auto-2026/12-20-010503.zip",
        ] {
            assert_eq!(parse_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn versions() {
        assert!(version_number("0.13.0") > version_number("0.12.9"));
        assert_eq!(version_number("0.13.0-dev"), version_number("0.13.0"));
        assert!(version_number("1.0.0") > version_number("0.99.99"));
    }

    fn manifest_for(db: &[u8], product: &str, version: &str) -> Vec<u8> {
        serde_json::to_vec(&Manifest {
            format: MANIFEST_FORMAT.into(),
            format_version: MANIFEST_VERSION,
            product: product.into(),
            version: version.into(),
            created_at: 1,
            name: "Test".into(),
            kind: "manual".into(),
            size: db.len() as u64,
            sha256: hex(&Sha256::digest(db)),
        })
        .unwrap()
    }

    #[test]
    fn unpack_checks_the_backup() {
        let db = b"SQLite format 3\0...";
        let good = zip::archive(&[("manifest.json", &manifest_for(db, "notiflag", "0.1.0")), (DATABASE_FILE, db)]);
        let (m, content) = unpack(&good, "notiflag").unwrap();
        assert_eq!((m.name.as_str(), content), ("Test", &db[..]));
        let err = |data: &[u8], product: &str| unpack(data, product).unwrap_err().1;
        assert_eq!(err(&good, "hub"), crate::i18n::en("err_backup_product"));
        let newer = zip::archive(&[("manifest.json", &manifest_for(db, "notiflag", "99.0.0")), (DATABASE_FILE, db)]);
        assert_eq!(err(&newer, "notiflag"), crate::i18n::en("err_backup_newer"));
        let other =
            zip::archive(&[("manifest.json", &manifest_for(b"other", "notiflag", "0.1.0")), (DATABASE_FILE, db)]);
        assert_eq!(err(&other, "notiflag"), crate::i18n::en("err_backup_damaged"));
        let no_db = zip::archive(&[("manifest.json", &manifest_for(db, "notiflag", "0.1.0"))]);
        assert_eq!(err(&no_db, "notiflag"), crate::i18n::en("err_backup_format"));
        assert_eq!(err(b"not a zip", "notiflag"), crate::i18n::en("err_backup_format"));
    }

    #[test]
    fn snapshot_restores_into_an_open_connection() {
        let work = std::env::temp_dir().join(format!("notiflag-backup-test-{}", random_token()));
        std::fs::create_dir_all(&work).unwrap();
        let live_path = work.join("live.sqlite");
        let live = store::open(live_path.to_str().unwrap()).unwrap();
        store::kv_set(&live, "marker", "before").unwrap();
        let data = snapshot(&live, &work).unwrap();
        store::kv_set(&live, "marker", "after").unwrap();

        let checked = work.join("checked.sqlite");
        std::fs::write(&checked, &data).unwrap();
        let c = inspect(&checked).unwrap();
        assert_eq!(c["incidents"], 0);
        assert!(c.get("customers").is_none());

        let mut live = live;
        let src = Connection::open_with_flags(&checked, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        rusqlite::backup::Backup::new(&src, &mut live).unwrap().run_to_completion(4096, Duration::ZERO, None).unwrap();
        store::migrate(&mut live, false).unwrap();
        assert_eq!(store::kv_get(&live, "marker").unwrap().as_deref(), Some("before"));
        let mode: String = live.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
        // Another connection sees the restored data too.
        let other = Connection::open(&live_path).unwrap();
        assert_eq!(store::kv_get(&other, "marker").unwrap().as_deref(), Some("before"));

        // Something that is not a Notiflag database, or not a database at all.
        let foreign = work.join("foreign.sqlite");
        Connection::open(&foreign).unwrap().execute_batch("CREATE TABLE x(a)").unwrap();
        assert_eq!(inspect(&foreign).unwrap_err().1, crate::i18n::en("err_backup_format"));
        let junk = work.join("junk.sqlite");
        std::fs::write(&junk, b"this is no database at all, just text").unwrap();
        assert_eq!(inspect(&junk).unwrap_err().1, crate::i18n::en("err_backup_damaged"));
        let _ = std::fs::remove_dir_all(&work);
    }
}
