//! SQLite persistence. One connection, WAL mode, integer unix timestamps.

use crate::{alarm, templates};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub type DbResult<T> = Result<T, rusqlite::Error>;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Incident {
    pub id: String,
    pub title: String,
    pub message: String,
    pub severity: String,
    pub targets: Vec<String>,
    pub status: String,
    pub source: String,
    pub ext_key: Option<String>,
    pub created_at: i64,
    pub starts_at: i64,
    pub ends_at: Option<i64>,
    pub resolved_at: Option<i64>,
    /// Who published it: a user name, "api", "monitoring:<integration>", "hub:<hub name>".
    pub created_by: String,
    /// Who approved a held message.
    pub approved_by: Option<String>,
    /// Who resolved it: as created_by, or "schedule".
    pub resolved_by: Option<String>,
    /// Silent alarms only: who could see it and what was done to reach someone.
    pub alarm: Option<AlarmState>,
}

/// How a silent alarm reached people. Kept with the incident and reported to the hub.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct AlarmState {
    /// The fallback recipients were added because nobody among the recipients was online.
    pub fallback: bool,
    /// Nobody who would see the alarm was online at the last check.
    pub unseen: bool,
    /// What happened, oldest first.
    pub events: Vec<AlarmEvent>,
    /// Escalation steps applied so far.
    pub escalated: usize,
    /// A test alarm (drill): labelled as such everywhere, never blocks a real one.
    pub test: bool,
    /// For a test alarm raised from the web interface: the user whose rule was used.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub test_as: String,
    /// Who said "I'll take care of it": a user name, with the computer for desktops.
    pub claimed_by: Option<String>,
    pub claimed_at: Option<i64>,
    /// What applied when the alarm was raised. Changing settings or rules later does not touch
    /// an open alarm. Missing for alarms from before 0.10: the settings apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<AlarmPlan>,
    /// Raised on a computer with several users at once (terminal server): hidden from the user
    /// who raised it, not from everyone on that computer.
    pub shared_host: bool,
    /// The computer in front of the session that raised it, if that was a remote one: hidden there too.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub device: String,
    /// Terminal servers on which the user who raised it has a session: hidden there from this user.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own_sessions: Vec<String>,
}

/// Recipients, escalation and fallback of one alarm, fixed when it is raised.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct AlarmPlan {
    /// The rule that applied; both empty for the standard settings.
    pub rule_id: String,
    pub rule: String,
    /// Recipients at the start. `Incident::targets` grows with escalation and fallback.
    pub targets: Vec<String>,
    pub escalation: Vec<EscalationStep>,
    pub fallback: String,
    pub fallback_targets: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AlarmEvent {
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<usize>,
    /// `fallback`, `unseen`, `seen`, `claimed` or `escalated` (with `step`, counted from 1).
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub name: String,
    pub subtitle: String,
    pub color: String,
    pub language: String,
    pub position: String,
    pub all_monitors: bool,
    pub height_px: i32,
    pub initial_height_px: i32,
    pub initial_seconds: u64,
    pub resolved_seconds: i64,
    pub over_fullscreen: bool,
    /// Full-screen Remote Desktop: overlay (bar on top), windowed (take it out of full screen), hide (no bar on that monitor).
    pub rdp_mode: String,
    /// Messages from a service-provider hub: publish, approve (hold as draft) or off.
    pub hub_messages: String,
    pub label_error: String,
    pub label_warning: String,
    pub label_info: String,
    pub label_resolved: String,
    pub label_alarm: String,
    /// Texts around claiming a silent alarm and its all-clear on the bar. Empty: the standard
    /// text in the server language (alarm::claim_texts).
    pub label_claim_hint: String,
    pub label_claim_question: String,
    pub label_claimed: String,
    pub label_clear_hint: String,
    pub label_clear_question: String,
    /// Sound per kind of message (alarm, error, warning, info, resolved): empty for none,
    /// a Windows sound alias (see sound::ALIASES) or `custom` for an uploaded WAV file.
    pub sound_alarm: String,
    pub sound_error: String,
    pub sound_warning: String,
    pub sound_info: String,
    pub sound_resolved: String,
    /// Silent alarm: a hotkey on the desktops raises a message (off by default).
    pub alarm_enabled: bool,
    /// Normalised, for example `Ctrl+Alt+Shift+H` (see alarm::parse_hotkey).
    pub alarm_hotkey: String,
    /// The hotkey has to be pressed twice within 3 seconds (against false alarms).
    pub alarm_double_press: bool,
    /// Title and text of the alarm message; `{user}` and `{computer}` are filled in.
    pub alarm_title: String,
    pub alarm_message: String,
    /// Recipients as for messages; empty means everyone.
    pub alarm_targets: Vec<String>,
    /// After an alarm from a desktop session is resolved, further ones from it are ignored this long.
    pub alarm_cooldown_seconds: i64,
    /// Ends the alarm message automatically after this many minutes; 0 keeps it until resolved.
    pub alarm_minutes: i64,
    /// When none of the recipients is online: `off`, `targets` (add `alarm_fallback_targets`)
    /// or `all` (every desktop).
    pub alarm_fallback: String,
    pub alarm_fallback_targets: Vec<String>,
    /// While nobody takes care of an alarm, it widens step by step (ascending minutes).
    /// Rules with other recipients depending on who raises the alarm are kept in a table of
    /// their own (see [`alarm_rules`]); they were part of the settings before 0.11.
    pub alarm_escalation: Vec<EscalationStep>,
    /// Inbound log of the monitoring integrations: entries are kept this many days (0 = no log)
    /// and at most `inbound_log_max` of them.
    pub inbound_log_days: i64,
    pub inbound_log_max: i64,
    /// Automatic backups: one a day, this many are kept (0 = off).
    pub backup_keep: i64,
    /// Computers quiet for longer than this (2–60 minutes) show up in the overview of computers
    /// that stopped contacting the server.
    pub overdue_minutes: i64,
    /// A message the desktops show on their own when they cannot reach this server (off by
    /// default). Kept by the desktops, so it also appears after a restart while the server is away.
    pub offline_enabled: bool,
    /// After this many minutes (1–60) or failed attempts (2–100), see `offline_after_unit`.
    pub offline_after_value: i64,
    /// `minutes` or `attempts`.
    pub offline_after_unit: String,
    /// `info`, `warning` or `error`.
    pub offline_severity: String,
    /// Empty: the standard text in the server language. `{since}` in the message: the time of
    /// the first failed attempt, filled in by the desktop.
    pub offline_title: String,
    pub offline_message: String,
    /// Cross-check (up to 5): when the network works (all local ones answer, and one external if any) but this
    /// server does not answer, only this server is down; then only `offline_admin_recipients` see a message.
    pub offline_checks: Vec<OfflineCheck>,
    /// Who sees the admin message, as recipients of messages. Each desktop is told by the server
    /// whether it is one of them; desktops get no list of people.
    pub offline_admin_recipients: Vec<String>,
    pub offline_admin_title: String,
    pub offline_admin_message: String,
    /// Texts per cause the desktop finds (empty: standard text). `offline_title`/`offline_message`
    /// are the text for an unknown cause, and stand in for empty ones on older clients.
    pub offline_no_network_title: String,
    pub offline_no_network_message: String,
    pub offline_dns_title: String,
    pub offline_dns_message: String,
    pub offline_local_network_title: String,
    pub offline_local_network_message: String,
    pub offline_internet_title: String,
    pub offline_internet_message: String,
    /// Users may hide the message on their computer until the server answers again.
    pub offline_dismiss: bool,
    /// Nothing in networks where the desktop never reached this server, and "no network" only
    /// after a cable connection and not on battery (decided by the desktop).
    pub offline_quiet_away: bool,
    /// Causes that show no message, see [`OFFLINE_CAUSES`].
    pub offline_off: Vec<String>,
}

/// The causes a desktop tells apart (client/src/offline.rs, `Cause::key`).
pub const OFFLINE_CAUSES: [&str; 6] = ["no_network", "dns", "local_network", "internet", "unknown", "server_only"];

/// A target the desktop checks while this server is out of reach: `host:port` (TCP) or an
/// http(s) URL (any answer counts as reachable).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct OfflineCheck {
    pub name: String,
    pub target: String,
    /// `local` (default, also for targets saved without one) or `external`.
    pub scope: String,
}

/// One rule of the silent alarm. `None` means: as in the standard settings. The first enabled
/// rule that fits whoever raises the alarm wins; without one, the standard settings apply.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct AlarmRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Keywords for finding rules again (`standort-nord`, `import-2026-12-15`).
    pub tags: Vec<String>,
    /// Who raises the alarm, written like recipients (never empty).
    pub sources: Vec<String>,
    /// Recipients as for messages; empty means everyone.
    pub targets: Vec<String>,
    pub escalation: Option<Vec<EscalationStep>>,
    /// `off`, `targets` or `all`, with `fallback_targets` for `targets`.
    pub fallback: Option<String>,
    pub fallback_targets: Vec<String>,
    pub title: Option<String>,
    pub message: Option<String>,
    /// The folder the rule is in (`Site North/IT`, at most three levels), empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
}

/// One escalation step: `minutes` after the alarm, it also goes to `targets`, or to every
/// desktop when `all` is set.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct EscalationStep {
    pub minutes: i64,
    pub all: bool,
    pub targets: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "Notiflag".into(),
            subtitle: String::new(),
            color: "#1f3a5f".into(),
            language: "en".into(),
            position: "top".into(),
            all_monitors: true,
            height_px: 44,
            initial_height_px: 88,
            initial_seconds: 5,
            resolved_seconds: 90,
            over_fullscreen: true,
            rdp_mode: "hide".into(),
            hub_messages: "publish".into(),
            label_error: String::new(),
            label_warning: String::new(),
            label_info: String::new(),
            label_resolved: String::new(),
            label_alarm: String::new(),
            label_claim_hint: String::new(),
            label_claim_question: String::new(),
            label_claimed: String::new(),
            label_clear_hint: String::new(),
            label_clear_question: String::new(),
            sound_alarm: String::new(),
            sound_error: String::new(),
            sound_warning: String::new(),
            sound_info: String::new(),
            sound_resolved: String::new(),
            alarm_enabled: false,
            alarm_hotkey: "Ctrl+Alt+Shift+H".into(),
            alarm_double_press: false,
            alarm_title: String::new(),
            alarm_message: String::new(),
            alarm_targets: Vec::new(),
            alarm_cooldown_seconds: 300,
            alarm_minutes: 0,
            alarm_fallback: "all".into(),
            alarm_fallback_targets: Vec::new(),
            alarm_escalation: Vec::new(),
            inbound_log_days: 7,
            inbound_log_max: 5000,
            backup_keep: 7,
            overdue_minutes: 5,
            offline_enabled: false,
            offline_after_value: 3,
            offline_after_unit: "minutes".into(),
            offline_severity: "warning".into(),
            offline_title: String::new(),
            offline_message: String::new(),
            offline_checks: Vec::new(),
            offline_admin_recipients: Vec::new(),
            offline_admin_title: String::new(),
            offline_admin_message: String::new(),
            offline_no_network_title: String::new(),
            offline_no_network_message: String::new(),
            offline_dns_title: String::new(),
            offline_dns_message: String::new(),
            offline_local_network_title: String::new(),
            offline_local_network_message: String::new(),
            offline_internet_title: String::new(),
            offline_internet_message: String::new(),
            offline_dismiss: true,
            offline_quiet_away: true,
            offline_off: Vec::new(),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Integration {
    pub id: String,
    pub name: String,
    pub unmatched: String,
    pub delay_seconds: i64,
    pub targets: Vec<String>,
    pub created_at: i64,
    pub last_seen: Option<i64>,
    pub events: i64,
}

/// A rule for monitoring events: the first whose pattern fits an event decides its text,
/// severity and recipients.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    /// What the rule is called in the web UI. Empty: it goes by its title. Need not be unique.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The id of the one integration it is for, empty for all. An id that no longer exists stays:
    /// such a rule fits nothing, it must never widen to every integration. In files: the name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    pub pattern: String,
    pub title: String,
    pub message: String,
    pub severity: String,
    pub targets: Vec<String>,
    /// Keywords for finding rules again.
    pub tags: Vec<String>,
    /// Switched off, the rule is skipped. Left out (files and rules before 0.12), it is on.
    pub enabled: bool,
    /// The folder the rule is in (`Site North/IT`, at most three levels), empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub folder: String,
}

impl Rule {
    /// Whether the rule is for events of this integration.
    pub fn is_for(&self, integration: &str) -> bool {
        self.source.is_empty() || self.source == integration
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            source: String::new(),
            pattern: String::new(),
            title: String::new(),
            message: String::new(),
            severity: String::new(),
            targets: Vec::new(),
            tags: Vec::new(),
            enabled: true,
            folder: String::new(),
        }
    }
}

const COLS: &str = "id,title,message,severity,targets,status,source,ext_key,created_at,starts_at,ends_at,resolved_at,\
                    created_by,approved_by,resolved_by,alarm";

fn list_json(raw: String) -> Vec<String> {
    serde_json::from_str(&raw).unwrap_or_default()
}
fn to_json(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
}

fn row_incident(r: &Row) -> rusqlite::Result<Incident> {
    Ok(Incident {
        id: r.get(0)?,
        title: r.get(1)?,
        message: r.get(2)?,
        severity: r.get(3)?,
        targets: list_json(r.get(4)?),
        status: r.get(5)?,
        source: r.get(6)?,
        ext_key: r.get(7)?,
        created_at: r.get(8)?,
        starts_at: r.get(9)?,
        ends_at: r.get(10)?,
        resolved_at: r.get(11)?,
        created_by: r.get(12)?,
        approved_by: r.get(13)?,
        resolved_by: r.get(14)?,
        alarm: r.get::<_, Option<String>>(15)?.and_then(|raw| serde_json::from_str(&raw).ok()),
    })
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS incidents(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, message TEXT NOT NULL, severity TEXT NOT NULL,
  targets TEXT NOT NULL DEFAULT '[]', status TEXT NOT NULL,
  source TEXT NOT NULL DEFAULT 'manual', ext_key TEXT,
  created_at INTEGER NOT NULL, starts_at INTEGER NOT NULL, ends_at INTEGER, resolved_at INTEGER,
  created_by TEXT NOT NULL DEFAULT '', approved_by TEXT, resolved_by TEXT);
CREATE INDEX IF NOT EXISTS idx_incidents_open ON incidents(source, ext_key) WHERE status != 'resolved';
CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS integrations(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, token_hash TEXT NOT NULL UNIQUE,
  unmatched TEXT NOT NULL, delay_seconds INTEGER NOT NULL, targets TEXT NOT NULL,
  created_at INTEGER NOT NULL, last_seen INTEGER, events INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS teams(
  id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE, targets TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS clients(
  computer TEXT PRIMARY KEY, user TEXT NOT NULL, last_seen INTEGER NOT NULL, version TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS sessions(
  computer TEXT NOT NULL, user TEXT NOT NULL, last_seen INTEGER NOT NULL, entra_oid TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(computer, user)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS delivered(
  incident TEXT NOT NULL, desk BLOB NOT NULL, PRIMARY KEY(incident, desk)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS entra_targets(
  target TEXT PRIMARY KEY, name TEXT NOT NULL DEFAULT '', members INTEGER NOT NULL DEFAULT 0,
  synced_at INTEGER, last_used INTEGER NOT NULL, error TEXT);
CREATE TABLE IF NOT EXISTS entra_members(
  target TEXT NOT NULL, member TEXT NOT NULL, PRIMARY KEY(target, member)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS rules(
  id TEXT PRIMARY KEY, pattern TEXT NOT NULL, title TEXT NOT NULL, message TEXT NOT NULL,
  severity TEXT NOT NULL, targets TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS alarm_rules(
  id TEXT PRIMARY KEY, position INTEGER NOT NULL, rule TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS rule_snapshots(
  id INTEGER PRIMARY KEY AUTOINCREMENT, kind TEXT NOT NULL, created_at INTEGER NOT NULL,
  trigger TEXT NOT NULL, actor TEXT NOT NULL, count INTEGER NOT NULL, rules TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS idx_rule_snapshots ON rule_snapshots(kind, id);
CREATE TABLE IF NOT EXISTS inbound_log(
  id INTEGER PRIMARY KEY AUTOINCREMENT, seq INTEGER NOT NULL, at INTEGER NOT NULL, last_at INTEGER NOT NULL,
  count INTEGER NOT NULL, integration TEXT NOT NULL, integration_name TEXT NOT NULL, result TEXT NOT NULL,
  reason TEXT NOT NULL, key TEXT NOT NULL, host TEXT NOT NULL, service TEXT NOT NULL, title TEXT NOT NULL,
  severity TEXT NOT NULL, problem INTEGER, rule TEXT NOT NULL, incident TEXT NOT NULL, format TEXT NOT NULL,
  path TEXT NOT NULL, payload TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS idx_inbound_seq ON inbound_log(seq);
CREATE INDEX IF NOT EXISTS idx_inbound_same ON inbound_log(integration, key, id);
CREATE INDEX IF NOT EXISTS idx_inbound_age ON inbound_log(last_at);
";

#[cfg(test)]
pub fn open(path: &str) -> DbResult<Connection> {
    open_for(path, false)
}

/// Opens the database and adds what is missing. `hub`: this server is connected to a service
/// provider's hub. Only then do notification groups from before 0.10 count as shared with the
/// provider, because the provider could address them until now. Without a hub nothing is shared
/// until somebody switches it on.
pub fn open_for(path: &str, hub: bool) -> DbResult<Connection> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;")?;
    migrate(&mut conn, hub)?;
    Ok(conn)
}

/// Adds the tables and columns that are missing, so a database of an older version (also one
/// just restored from a backup) gets the current layout. `hub` as for [`open_for`].
pub fn migrate(conn: &mut Connection, hub: bool) -> DbResult<()> {
    let tx = conn.transaction()?;
    let exists = |table: &str| -> DbResult<bool> {
        tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name=?1)", [table], |r| r.get(0))
    };
    let (had_sessions, had_alarm_rules) = (exists("sessions")?, exists("alarm_rules")?);
    tx.execute_batch(SCHEMA)?;
    // Columns added to existing databases after their tables were created.
    for (table, column, definition) in [
        ("incidents", "created_by", "TEXT NOT NULL DEFAULT ''"),
        ("incidents", "approved_by", "TEXT"),
        ("incidents", "resolved_by", "TEXT"),
        ("clients", "version", "TEXT NOT NULL DEFAULT ''"),
        ("incidents", "alarm", "TEXT"),
        ("incidents", "former_targets", "TEXT NOT NULL DEFAULT '[]'"),
        ("incidents", "reached", "INTEGER"),
        ("incidents", "version", "INTEGER NOT NULL DEFAULT 0"),
        ("incidents", "changed_by", "TEXT NOT NULL DEFAULT ''"),
        ("incidents", "changed_at", "INTEGER"),
        ("clients", "entra_oid", "TEXT NOT NULL DEFAULT ''"),
        ("clients", "signed_off_at", "INTEGER NOT NULL DEFAULT 0"),
        ("clients", "off_reason", "TEXT NOT NULL DEFAULT ''"),
        // 0: unknown, the computer was there before 0.14.
        ("clients", "first_seen", "INTEGER NOT NULL DEFAULT 0"),
        ("clients", "terminal", "INTEGER NOT NULL DEFAULT 0"),
        ("teams", "shared", "INTEGER NOT NULL DEFAULT 0"),
        ("rules", "position", "INTEGER NOT NULL DEFAULT 0"),
        ("rules", "tags", "TEXT NOT NULL DEFAULT '[]'"),
        ("rules", "enabled", "INTEGER NOT NULL DEFAULT 1"),
        ("rules", "folder", "TEXT NOT NULL DEFAULT ''"),
        ("rules", "name", "TEXT NOT NULL DEFAULT ''"),
        ("rules", "source", "TEXT NOT NULL DEFAULT ''"),
    ] {
        let present: i64 =
            tx.query_row("SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name=?2", params![table, column], |r| {
                r.get(0)
            })?;
        if present == 0 {
            tx.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"))?;
            if hub && (table, column) == ("teams", "shared") {
                tx.execute("UPDATE teams SET shared=1", [])?;
            }
            if (table, column) == ("rules", "position") {
                // Keep the order that applied so far: oldest first.
                tx.execute(
                    "UPDATE rules SET position=(SELECT COUNT(*) FROM rules AS o
                       WHERE o.created_at < rules.created_at OR (o.created_at = rules.created_at AND o.id < rules.id))",
                    [],
                )?;
            }
        }
    }
    if !had_alarm_rules {
        move_alarm_rules(&tx)?;
    }
    if !had_sessions {
        // So that an alarm open during the update still finds its recipients online.
        tx.execute(
            "INSERT OR IGNORE INTO sessions(computer,user,last_seen,entra_oid)
             SELECT computer, lower(substr(user, instr(user,'\\')+1)), last_seen, entra_oid FROM clients",
            [],
        )?;
    }
    tx.commit()
}

// ---- settings / logo -------------------------------------------------------

/// Stored settings as raw JSON; keys may be missing after an upgrade.
pub fn load_settings_raw(conn: &Connection) -> DbResult<Option<serde_json::Value>> {
    let raw: Option<String> =
        conn.query_row("SELECT value FROM kv WHERE key='settings'", [], |r| r.get(0)).optional()?;
    Ok(raw.and_then(|s| serde_json::from_str(&s).ok()))
}
pub fn save_settings(conn: &Connection, s: &Settings) -> DbResult<()> {
    let raw = serde_json::to_string(s).unwrap_or_default();
    conn.execute(
        "INSERT INTO kv(key,value) VALUES('settings',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [raw],
    )?;
    Ok(())
}
/// A text value from the key-value table.
pub fn kv_get(conn: &Connection, key: &str) -> DbResult<Option<String>> {
    conn.query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).optional()
}
pub fn kv_set(conn: &Connection, key: &str, value: &str) -> DbResult<()> {
    conn.execute(
        "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [key, value],
    )?;
    Ok(())
}
/// Desktops seen since `since` (no upper bound, unlike [`computers`]).
pub fn count_computers(conn: &Connection, since: i64) -> DbResult<i64> {
    conn.query_row("SELECT COUNT(*) FROM clients WHERE last_seen>=?1", [since], |r| r.get(0))
}
pub fn logo(conn: &Connection) -> DbResult<Option<(Vec<u8>, String)>> {
    let data: Option<Vec<u8>> = conn.query_row("SELECT value FROM kv WHERE key='logo'", [], |r| r.get(0)).optional()?;
    let mime: Option<String> =
        conn.query_row("SELECT value FROM kv WHERE key='logo_mime'", [], |r| r.get(0)).optional()?;
    Ok(data.zip(mime))
}
/// An uploaded sound for one kind of message: (WAV data, short hash).
pub fn sound(conn: &Connection, kind: &str) -> DbResult<Option<(Vec<u8>, String)>> {
    let data: Option<Vec<u8>> =
        conn.query_row("SELECT value FROM kv WHERE key=?1", [format!("sound:{kind}")], |r| r.get(0)).optional()?;
    let hash: Option<String> =
        conn.query_row("SELECT value FROM kv WHERE key=?1", [format!("sound_hash:{kind}")], |r| r.get(0)).optional()?;
    Ok(data.zip(hash))
}
pub fn set_sound(conn: &Connection, kind: &str, sound: Option<(&[u8], &str)>) -> DbResult<()> {
    conn.execute("DELETE FROM kv WHERE key IN (?1,?2)", [format!("sound:{kind}"), format!("sound_hash:{kind}")])?;
    if let Some((data, hash)) = sound {
        conn.execute("INSERT INTO kv(key,value) VALUES(?1,?2)", params![format!("sound:{kind}"), data])?;
        conn.execute("INSERT INTO kv(key,value) VALUES(?1,?2)", params![format!("sound_hash:{kind}"), hash])?;
    }
    Ok(())
}
pub fn set_logo(conn: &Connection, logo: Option<(&[u8], &str)>) -> DbResult<()> {
    conn.execute("DELETE FROM kv WHERE key IN ('logo','logo_mime')", [])?;
    if let Some((data, mime)) = logo {
        conn.execute("INSERT INTO kv(key,value) VALUES('logo',?1)", params![data])?;
        conn.execute("INSERT INTO kv(key,value) VALUES('logo_mime',?1)", params![mime])?;
    }
    Ok(())
}

// ---- incidents -------------------------------------------------------------

pub fn insert_incident(conn: &Connection, i: &Incident) -> DbResult<()> {
    conn.execute(
        &format!(
            "INSERT INTO incidents({COLS},reached) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)"
        ),
        params![
            i.id,
            i.title,
            i.message,
            i.severity,
            to_json(&i.targets),
            i.status,
            i.source,
            i.ext_key,
            i.created_at,
            i.starts_at,
            i.ends_at,
            i.resolved_at,
            i.created_by,
            i.approved_by,
            i.resolved_by,
            i.alarm.as_ref().and_then(|a| serde_json::to_string(a).ok()),
            // Counted from now on, see `save_delivered`; silent alarms are not.
            i.alarm.is_none().then_some(COUNTING)
        ],
    )?;
    Ok(())
}

/// `incidents.reached` while desks are being counted in `delivered`. After the end it is their
/// number; NULL for silent alarms and for messages from before 0.14.
const COUNTING: i64 = -1;

/// Stores which desks have been given which message. A message that is over keeps only the number.
/// Returns the messages still being counted.
pub fn save_delivered(conn: &Connection, new: &[(String, [u8; 16])]) -> DbResult<HashSet<String>> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut st = tx.prepare_cached(
            "INSERT OR IGNORE INTO delivered(incident,desk)
             SELECT ?1,?2 WHERE EXISTS(SELECT 1 FROM incidents WHERE id=?1 AND reached=-1)",
        )?;
        for (incident, desk) in new {
            st.execute(params![incident, &desk[..]])?;
        }
    }
    tx.execute(
        "UPDATE incidents SET reached=(SELECT COUNT(*) FROM delivered WHERE incident=id)
         WHERE reached=-1 AND status IN ('resolved','discarded')",
        [],
    )?;
    tx.execute("DELETE FROM delivered WHERE incident NOT IN (SELECT id FROM incidents WHERE reached=-1)", [])?;
    let running = tx
        .prepare_cached("SELECT id FROM incidents WHERE reached=-1")?
        .query_map([], |r| r.get(0))?
        .collect::<DbResult<_>>()?;
    tx.commit()?;
    Ok(running)
}

/// The desks counted so far, per running message.
pub fn delivered(conn: &Connection) -> DbResult<HashMap<String, HashSet<[u8; 16]>>> {
    let mut all: HashMap<String, HashSet<[u8; 16]>> = HashMap::new();
    let mut st = conn.prepare("SELECT incident,desk FROM delivered")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, [u8; 16]>(1)?)))? {
        let (incident, desk) = row?;
        all.entry(incident).or_default().insert(desk);
    }
    Ok(all)
}

/// On how many desks each message arrived, running or over. Messages nobody counted are missing.
pub fn reached(conn: &Connection) -> DbResult<HashMap<String, i64>> {
    let mut st = conn.prepare(
        "SELECT id, CASE WHEN reached=-1 THEN (SELECT COUNT(*) FROM delivered WHERE incident=id) ELSE reached END
         FROM incidents WHERE reached IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

/// Who changed the text of a message last. The version counts its changes, so that of two admins
/// changing it at the same time the second one is told.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Changed {
    pub version: i64,
    pub by: String,
    pub at: Option<i64>,
}

impl Changed {
    /// Adds it to a message for the web UI; never changed: version 0 and nobody.
    pub fn add_to(&self, message: &mut serde_json::Value) {
        message["version"] = self.version.into();
        message["changed_by"] = (self.version > 0).then_some(self.by.as_str()).into();
        message["changed_at"] = self.at.into();
    }
}

/// The messages that were changed.
pub fn all_changed(conn: &Connection) -> DbResult<HashMap<String, Changed>> {
    let mut st = conn.prepare("SELECT id,version,changed_by,changed_at FROM incidents WHERE version>0")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, Changed { version: r.get(1)?, by: r.get(2)?, at: r.get(3)? })))?;
    rows.collect()
}
pub fn changed(conn: &Connection, id: &str) -> DbResult<Changed> {
    let found = conn
        .query_row("SELECT version,changed_by,changed_at FROM incidents WHERE id=?1", [id], |r| {
            Ok(Changed { version: r.get(0)?, by: r.get(1)?, at: r.get(2)? })
        })
        .optional()?;
    Ok(found.unwrap_or_default())
}

/// Stores the new text, severity and times of a message that is not over. Nothing else changes.
pub fn change_incident(conn: &Connection, i: &Incident, by: &str) -> DbResult<usize> {
    conn.execute(
        "UPDATE incidents SET title=?1, message=?2, severity=?3, starts_at=?4, ends_at=?5,
           version=version+1, changed_by=?6, changed_at=?7 WHERE id=?8 AND status='active'",
        params![i.title, i.message, i.severity, i.starts_at, i.ends_at, by, now(), i.id],
    )
}

/// Stores who a silent alarm goes to now and how it got there.
pub fn set_alarm_reach(conn: &Connection, id: &str, targets: &[String], state: &AlarmState) -> DbResult<usize> {
    conn.execute(
        "UPDATE incidents SET targets=?1, alarm=?2 WHERE id=?3",
        params![to_json(targets), serde_json::to_string(state).unwrap_or_default(), id],
    )
}

/// Messages that are not over: active (also those that have not started yet) and waiting for approval.
pub fn open_incidents(conn: &Connection) -> DbResult<Vec<Incident>> {
    let mut st = conn.prepare(&format!("SELECT {COLS} FROM incidents WHERE status IN ('active','draft')"))?;
    let rows = st.query_map([], row_incident)?;
    rows.collect()
}

/// Stores the recipients of a message under the new name of a notification group. The ones it had
/// before are kept: the service provider's hub goes on using them (see [`former_targets`]).
fn rename_targets(conn: &Connection, i: &Incident, before: &[String]) -> DbResult<()> {
    let mut former = former_targets(conn, &i.id)?;
    former.extend(before.iter().filter(|t| !i.targets.contains(t)).cloned());
    conn.execute(
        "UPDATE incidents SET targets=?1, alarm=?2, former_targets=?3 WHERE id=?4",
        params![
            to_json(&i.targets),
            i.alarm.as_ref().and_then(|a| serde_json::to_string(a).ok()),
            to_json(&former),
            i.id
        ],
    )?;
    Ok(())
}

/// Recipients a message had under names its notification groups no longer have.
pub fn former_targets(conn: &Connection, id: &str) -> DbResult<Vec<String>> {
    let raw: Option<String> =
        conn.query_row("SELECT former_targets FROM incidents WHERE id=?1", [id], |r| r.get(0)).optional()?;
    Ok(raw.map(list_json).unwrap_or_default())
}

/// Newest incidents for the admin view.
pub fn recent_incidents(conn: &Connection, limit: i64) -> DbResult<Vec<Incident>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM incidents ORDER BY (status IN ('resolved','discarded')), created_at DESC LIMIT ?1"
    ))?;
    let rows = st.query_map([limit], row_incident)?;
    rows.collect()
}

/// What clients may currently see: started active incidents plus recently resolved ones. One that
/// was called off before it began was never on a screen, so it does not get an all-clear.
pub fn live_incidents(conn: &Connection, resolved_seconds: i64) -> DbResult<Vec<Incident>> {
    let now = now();
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM incidents
         WHERE (status='active' AND starts_at<=?1 AND (ends_at IS NULL OR ends_at>?1))
            OR (status='resolved' AND resolved_at>?2 AND resolved_at>=starts_at)
         ORDER BY (status='resolved'),
                  CASE severity WHEN 'alarm' THEN -1 WHEN 'error' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END,
                  created_at DESC"
    ))?;
    let rows = st.query_map(params![now, now - resolved_seconds], row_incident)?;
    rows.collect()
}

pub fn resolve_incident(conn: &Connection, id: &str, by: &str) -> DbResult<usize> {
    conn.execute(
        "UPDATE incidents SET status='resolved', resolved_at=?1, resolved_by=?2 WHERE id=?3 AND status='active'",
        params![now(), by, id],
    )
}
/// Shows a waiting message with the words and recipients of `i`, and stores `rules` (the whole
/// list) with it: both or neither. Does nothing when the message does not wait any more.
pub fn approve(conn: &Connection, i: &Incident, by: &str, rules: Option<&[Rule]>) -> DbResult<usize> {
    let tx = conn.unchecked_transaction()?;
    let n = tx.execute(
        "UPDATE incidents SET status='active', starts_at=?1, approved_by=?2, title=?3, message=?4, severity=?5, targets=?6
         WHERE id=?7 AND status='draft'",
        params![now(), by, i.title, i.message, i.severity, to_json(&i.targets), i.id],
    )?;
    if let (1, Some(rules)) = (n, rules) {
        write_rules(&tx, rules)?;
    }
    tx.commit()?;
    Ok(n)
}

pub fn delete_incident(conn: &Connection, id: &str) -> DbResult<usize> {
    conn.execute("DELETE FROM incidents WHERE id=?1", [id])
}

/// A message from the hub that is turned down here is kept as `discarded`, so the next
/// sync does not bring it back and the hub can be told who declined it.
pub fn discard_incident(conn: &Connection, id: &str, by: &str) -> DbResult<usize> {
    conn.execute(
        "UPDATE incidents SET status='discarded', resolved_at=?1, resolved_by=?2 WHERE id=?3 AND status='draft'",
        params![now(), by, id],
    )
}

/// A discarded hub message that the provider has resolved since: `ends_at` records when
/// that was noticed here (a discarded message has no other use for it).
pub fn close_discarded(conn: &Connection, id: &str) -> DbResult<usize> {
    conn.execute(
        "UPDATE incidents SET ends_at=?1 WHERE id=?2 AND status='discarded' AND ends_at IS NULL",
        params![now(), id],
    )
}

/// Discarded messages from one source that the provider has not resolved yet.
pub fn discarded_open_by_source(conn: &Connection, source: &str) -> DbResult<Vec<Incident>> {
    let mut st = conn
        .prepare(&format!("SELECT {COLS} FROM incidents WHERE source=?1 AND status='discarded' AND ends_at IS NULL"))?;
    let rows = st.query_map([source], row_incident)?;
    rows.collect()
}

/// What happened locally to the messages that came from one source, newest first.
pub fn states_by_source(conn: &Connection, source: &str) -> DbResult<Vec<Incident>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM incidents WHERE source=?1 AND ext_key IS NOT NULL ORDER BY created_at DESC LIMIT 200"
    ))?;
    let rows = st.query_map([source], row_incident)?;
    rows.collect()
}

/// Periodic housekeeping: end scheduled incidents, drop old history.
pub fn housekeeping(conn: &Connection, retention_days: i64) -> DbResult<()> {
    let now = now();
    conn.execute(
        "UPDATE incidents SET status='resolved', resolved_at=ends_at, resolved_by='schedule'
         WHERE status='active' AND ends_at IS NOT NULL AND ends_at<=?1",
        [now],
    )?;
    conn.execute(
        "DELETE FROM incidents WHERE status IN ('resolved','discarded') AND resolved_at<?1",
        [now - retention_days * 86_400],
    )?;
    Ok(())
}

pub fn incident(conn: &Connection, id: &str) -> DbResult<Option<Incident>> {
    conn.query_row(&format!("SELECT {COLS} FROM incidents WHERE id=?1"), [id], row_incident).optional()
}

pub fn open_by_key(conn: &Connection, source: &str, key: &str) -> DbResult<Option<Incident>> {
    conn.query_row(
        &format!("SELECT {COLS} FROM incidents WHERE source=?1 AND ext_key=?2 AND status!='resolved' AND status!='discarded' LIMIT 1"),
        params![source, key],
        row_incident,
    )
    .optional()
}

/// External keys of all open incidents of a source that start with `prefix`.
pub fn open_keys(conn: &Connection, source: &str, prefix: &str) -> DbResult<Vec<String>> {
    let mut st = conn.prepare(
        "SELECT DISTINCT ext_key FROM incidents WHERE source=?1 AND status!='resolved' AND status!='discarded'
         AND substr(ext_key,1,length(?2))=?2",
    )?;
    let rows = st.query_map(params![source, prefix], |r| r.get(0))?;
    rows.collect()
}

/// Most recent incident with this source and external key, whatever its state.
pub fn latest_by_key(conn: &Connection, source: &str, key: &str) -> DbResult<Option<Incident>> {
    conn.query_row(
        &format!(
            "SELECT {COLS} FROM incidents WHERE source=?1 AND ext_key=?2 ORDER BY created_at DESC, rowid DESC LIMIT 1"
        ),
        params![source, key],
        row_incident,
    )
    .optional()
}

/// How many incidents of a source were created since `since` (whatever their state now).
pub fn count_created_since(conn: &Connection, source: &str, since: i64) -> DbResult<i64> {
    conn.query_row("SELECT COUNT(*) FROM incidents WHERE source=?1 AND created_at>=?2", params![source, since], |r| {
        r.get(0)
    })
}

/// Silent alarms raised since `since`, test alarms left out.
pub fn count_real_alarms_since(conn: &Connection, since: i64) -> DbResult<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM incidents WHERE source='alarm' AND created_at>=?1
           AND COALESCE(json_extract(alarm,'$.test'),0)=0",
        [since],
        |r| r.get(0),
    )
}

/// Incidents from one source that are not resolved yet (active or draft).
pub fn open_by_source(conn: &Connection, source: &str) -> DbResult<Vec<Incident>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COLS} FROM incidents WHERE source=?1 AND status!='resolved' AND status!='discarded'"
    ))?;
    let rows = st.query_map([source], row_incident)?;
    rows.collect()
}

// ---- desktops seen ------------------------------------------------------------

/// A desktop seen since the last flush.
#[derive(Default)]
pub struct SeenClient {
    pub computer: String,
    pub user: String,
    /// Empty for clients before 0.5.1, which keeps the stored value.
    pub version: String,
    pub seen: i64,
    /// Checked Entra ID identity at this contact; empty without one.
    pub entra_oid: String,
    /// Whether the computer is a terminal server; clients before 0.14 do not say, which keeps the
    /// stored value.
    pub terminal: Option<bool>,
}

/// Stores these contacts. A contact after the goodbye takes the reason for it away.
pub fn record_clients(conn: &Connection, entries: &[SeenClient]) -> DbResult<()> {
    let mut st = conn.prepare(
        "INSERT INTO clients(computer,user,version,last_seen,entra_oid,first_seen,terminal)
         VALUES (?1,?2,?3,?4,?5,?4,COALESCE(?6,0))
         ON CONFLICT(computer) DO UPDATE SET user=excluded.user,
           version=CASE WHEN excluded.version='' THEN version ELSE excluded.version END,
           last_seen=MAX(last_seen, excluded.last_seen),
           off_reason=CASE WHEN excluded.last_seen>signed_off_at THEN '' ELSE off_reason END,
           terminal=COALESCE(?6, terminal),
           entra_oid=excluded.entra_oid",
    )?;
    let mut session = conn.prepare(
        "INSERT INTO sessions(computer,user,last_seen,entra_oid) VALUES (?1,?2,?3,?4)
         ON CONFLICT(computer,user) DO UPDATE SET last_seen=MAX(last_seen, excluded.last_seen),
           entra_oid=excluded.entra_oid",
    )?;
    for c in entries {
        st.execute(params![c.computer, c.user, c.version, c.seen, c.entra_oid, c.terminal])?;
        session.execute(params![c.computer, short_user(&c.user), c.seen, c.entra_oid])?;
    }
    // Only who is signed in right now matters, so this does not become a record of who worked where.
    conn.execute("DELETE FROM sessions WHERE last_seen<?1", [now() - SESSION_KEEP_SECONDS])?;
    Ok(())
}

/// Sessions are forgotten this long after their last contact.
const SESSION_KEEP_SECONDS: i64 = 600;

/// The user name without domain, lower case.
pub fn short_user(user: &str) -> String {
    user.rsplit('\\').next().unwrap_or("").trim().to_lowercase()
}

/// One user signed in at one computer. A terminal server has many, a PC usually one.
pub struct DeskSession {
    pub computer: String,
    /// See [`short_user`].
    pub user: String,
    pub entra_oid: String,
}

/// Sessions with a contact since `since`.
pub fn sessions(conn: &Connection, since: i64) -> DbResult<Vec<DeskSession>> {
    let mut st = conn.prepare("SELECT computer,user,entra_oid FROM sessions WHERE last_seen>=?1")?;
    let rows =
        st.query_map([since], |r| Ok(DeskSession { computer: r.get(0)?, user: r.get(1)?, entra_oid: r.get(2)? }))?;
    rows.collect()
}

/// Whether someone other than `user` is signed in at this computer (lower case) too.
pub fn others_signed_in(conn: &Connection, computer: &str, user: &str, since: i64) -> DbResult<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sessions WHERE computer=?1 AND user NOT IN (?2,'') AND last_seen>=?3)",
        params![computer, short_user(user), since],
        |r| r.get(0),
    )
}

/// Whether this computer (lower case) is a terminal server, as its client says.
pub fn is_terminal(conn: &Connection, computer: &str) -> DbResult<bool> {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM clients WHERE computer=?1 AND terminal=1)", [computer], |r| r.get(0))
}

/// The terminal servers on which `user` is signed in.
pub fn terminals_of(conn: &Connection, user: &str, since: i64) -> DbResult<Vec<String>> {
    conn.prepare(
        "SELECT s.computer FROM sessions s JOIN clients c ON c.computer=s.computer
         WHERE s.user=?1 AND s.last_seen>=?2 AND c.terminal=1 ORDER BY s.computer",
    )?
    .query_map(params![short_user(user), since], |r| r.get(0))?
    .collect()
}

/// The user seen last at this computer (lower case), and the Entra ID account they proved.
pub fn last_user(conn: &Connection, computer: &str) -> DbResult<Option<(String, String)>> {
    conn.query_row("SELECT user,entra_oid FROM clients WHERE computer=?1", [computer], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
}

/// The Entra ID account `user` proved at their last contact from this computer (lower case).
pub fn session_account(conn: &Connection, computer: &str, user: &str) -> DbResult<Option<String>> {
    let user = short_user(user);
    let session: Option<String> = conn
        .query_row("SELECT entra_oid FROM sessions WHERE computer=?1 AND user=?2", [computer, &user], |r| r.get(0))
        .optional()?;
    let oid = match session {
        Some(oid) => Some(oid),
        None => last_user(conn, computer)?.filter(|(last, _)| short_user(last) == user).map(|(_, oid)| oid),
    };
    Ok(oid.filter(|oid| !oid.is_empty()))
}

#[derive(Serialize, Clone, Debug)]
pub struct Computer {
    pub computer: String,
    pub user: String,
    pub version: String,
    pub last_seen: i64,
    /// The desktop proved an Entra ID account at its last contact.
    pub entra: bool,
    #[serde(skip)]
    pub entra_oid: String,
    /// When the client last said goodbye (sign-out, shutdown, sleep); 0 = never.
    pub signed_off_at: i64,
    /// Why, one of [`OFF_REASONS`]; empty if it is there or did not say (clients before 0.14).
    pub off_reason: String,
    /// First contact; 0 = before 0.14, unknown.
    pub first_seen: i64,
    /// A terminal server, as its client says.
    pub terminal: bool,
}

/// Why a client says goodbye.
pub const OFF_REASONS: [&str; 3] = ["signout", "shutdown", "sleep"];

/// A client says goodbye: the user signs out, Windows shuts down or goes to sleep. That ends the
/// session of this user only; the computer (lower case) is signed off once nobody else is there.
/// `waiting` are the contacts of this computer not stored yet: they count as well. `reason` is one
/// of [`OFF_REASONS`] or empty; the one of the last session counts for the computer.
pub fn sign_off(
    conn: &Connection,
    waiting: &[SeenClient],
    computer: &str,
    user: &str,
    reason: &str,
    at: i64,
) -> DbResult<()> {
    let tx = conn.unchecked_transaction()?;
    record_clients(&tx, waiting)?;
    tx.execute("DELETE FROM sessions WHERE computer=?1 AND user=?2", [computer, &short_user(user)])?;
    if !others_signed_in(&tx, computer, user, at - alarm::ONLINE_SECONDS)? {
        tx.execute(
            "UPDATE clients SET signed_off_at=?2, off_reason=?3 WHERE computer=?1",
            params![computer, at, reason],
        )?;
    }
    tx.commit()
}

/// Whether this computer (lower case) has contacted the server since `since`.
pub fn client_seen_since(conn: &Connection, computer: &str, since: i64) -> DbResult<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM clients WHERE computer=?1 AND last_seen>=?2)",
        params![computer, since],
        |r| r.get(0),
    )
}

const COMPUTER_COLS: &str = "computer,user,version,last_seen,entra_oid,signed_off_at,off_reason,first_seen,terminal";
fn row_computer(r: &rusqlite::Row) -> DbResult<Computer> {
    let entra_oid: String = r.get(4)?;
    Ok(Computer {
        computer: r.get(0)?,
        user: r.get(1)?,
        version: r.get(2)?,
        last_seen: r.get(3)?,
        entra: !entra_oid.is_empty(),
        entra_oid,
        signed_off_at: r.get(5)?,
        off_reason: r.get(6)?,
        first_seen: r.get(7)?,
        terminal: r.get(8)?,
    })
}

/// Computers seen since `since`, most recent first.
pub fn computers(conn: &Connection, since: i64) -> DbResult<Vec<Computer>> {
    let mut st = conn.prepare(&format!(
        "SELECT {COMPUTER_COLS} FROM clients WHERE last_seen>=?1 ORDER BY last_seen DESC LIMIT 5000"
    ))?;
    let rows = st.query_map([since], row_computer)?;
    rows.collect()
}

/// One computer (lower case), if it was seen since `since`.
pub fn computer(conn: &Connection, name: &str, since: i64) -> DbResult<Option<Computer>> {
    let sql = format!("SELECT {COMPUTER_COLS} FROM clients WHERE computer=?1 AND last_seen>=?2");
    conn.query_row(&sql, params![name, since], row_computer).optional()
}

/// The computers that came last, with their first contact; those from before 0.14 are not known.
pub fn newest_computers(conn: &Connection, since: i64, count: usize) -> DbResult<Vec<(String, i64)>> {
    let mut st = conn.prepare(
        "SELECT computer,first_seen FROM clients WHERE first_seen>=MAX(?1,1)
         ORDER BY first_seen DESC, computer LIMIT ?2",
    )?;
    let rows = st.query_map(params![since, count as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
    rows.collect()
}

// ---- notification groups ---------------------------------------------------------

/// A named set of recipients, addressed as `team:<name>` (also from a hub).
#[derive(Serialize, Clone, Debug)]
pub struct Team {
    pub id: String,
    pub name: String,
    pub targets: Vec<String>,
    /// The service provider's hub may know the name and address the group.
    pub shared: bool,
}

pub fn teams(conn: &Connection) -> DbResult<Vec<Team>> {
    let mut st = conn.prepare("SELECT id,name,targets,shared FROM teams ORDER BY name COLLATE NOCASE")?;
    let rows = st.query_map([], |r| {
        Ok(Team { id: r.get(0)?, name: r.get(1)?, targets: list_json(r.get(2)?), shared: r.get(3)? })
    })?;
    rows.collect()
}
pub fn team_name_taken(conn: &Connection, name: &str, except: &str) -> DbResult<bool> {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM teams WHERE name=?1 AND id!=?2)", params![name, except], |r| r.get(0))
}
pub fn save_team(conn: &Connection, t: &Team) -> DbResult<()> {
    conn.execute(
        "INSERT INTO teams(id,name,targets,created_at,shared) VALUES (?1,?2,?3,?4,?5)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name, targets=excluded.targets, shared=excluded.shared",
        params![t.id, t.name, to_json(&t.targets), now(), t.shared],
    )?;
    Ok(())
}
/// Deletes a notification group nothing names any more. A star is only a shortcut: it goes with it.
pub fn delete_team(conn: &Connection, id: &str) -> DbResult<usize> {
    let tx = conn.unchecked_transaction()?;
    let name: Option<String> = tx.query_row("SELECT name FROM teams WHERE id=?1", [id], |r| r.get(0)).optional()?;
    if let Some(name) = name {
        let mut favourites = favourites(&tx)?;
        let before = favourites.len();
        favourites.retain(|t| !alarm::is_team(t, &name));
        if favourites.len() != before {
            set_favourites(&tx, &favourites)?;
        }
    }
    let deleted = tx.execute("DELETE FROM teams WHERE id=?1", [id])?;
    tx.commit()?;
    Ok(deleted)
}

/// Recipients with a star, in their order.
pub fn favourites(conn: &Connection) -> DbResult<Vec<String>> {
    Ok(kv_get(conn, "favourites")?.map(list_json).unwrap_or_default())
}
pub fn set_favourites(conn: &Connection, favourites: &[String]) -> DbResult<()> {
    kv_set(conn, "favourites", &to_json(favourites))
}

/// Everything kept in memory that names notification groups.
#[derive(Clone)]
pub struct TeamUsers {
    pub settings: Settings,
    pub alarm_rules: Vec<AlarmRule>,
    pub monitoring_rules: Vec<Rule>,
}

/// Stores a notification group. If it was called `old` before, every place that names it follows:
/// settings, rules, integrations and the messages that are not over. All of it or nothing.
/// Returns the groups, and what `users` became if anything there changed.
pub fn save_team_everywhere(
    conn: &Connection,
    team: &Team,
    old: Option<&str>,
    users: &TeamUsers,
) -> DbResult<(Vec<Team>, TeamUsers)> {
    let tx = conn.unchecked_transaction()?;
    save_team(&tx, team)?;
    let mut now = users.clone();
    if let Some(old) = old {
        if alarm::rename_team(&mut now.settings, old, &team.name) {
            save_settings(&tx, &now.settings)?;
        }
        if alarm::rename_team_in_rules(&mut now.alarm_rules, old, &team.name) {
            write_alarm_rules(&tx, &now.alarm_rules)?;
        }
        if alarm::rename_team_in_monitoring(&mut now.monitoring_rules, old, &team.name) {
            write_rules(&tx, &now.monitoring_rules)?;
        }
        let mut starred = favourites(&tx)?;
        if alarm::rename_in([&mut starred], old, &team.name) {
            set_favourites(&tx, &starred)?;
        }
        templates::rename_team(&tx, old, &team.name)?;
        for mut i in integrations(&tx)? {
            if alarm::rename_team_in_integration(&mut i, old, &team.name) {
                update_integration(&tx, &i)?;
            }
        }
        for mut i in open_incidents(&tx)? {
            let before = i.targets.clone();
            if alarm::rename_team_in_incident(&mut i, old, &team.name) {
                rename_targets(&tx, &i, &before)?;
            }
        }
    }
    let all = teams(&tx)?;
    tx.commit()?;
    Ok((all, now))
}

// ---- integrations ----------------------------------------------------------

fn row_integration(r: &Row) -> rusqlite::Result<Integration> {
    Ok(Integration {
        id: r.get(0)?,
        name: r.get(1)?,
        unmatched: r.get(2)?,
        delay_seconds: r.get(3)?,
        targets: list_json(r.get(4)?),
        created_at: r.get(5)?,
        last_seen: r.get(6)?,
        events: r.get(7)?,
    })
}
const INTEGRATION_COLS: &str = "id,name,unmatched,delay_seconds,targets,created_at,last_seen,events";

pub fn integrations(conn: &Connection) -> DbResult<Vec<Integration>> {
    let mut st = conn.prepare(&format!("SELECT {INTEGRATION_COLS} FROM integrations ORDER BY name COLLATE NOCASE"))?;
    let rows = st.query_map([], row_integration)?;
    rows.collect()
}
pub fn integration_by_hash(conn: &Connection, hash: &str) -> DbResult<Option<Integration>> {
    conn.query_row(&format!("SELECT {INTEGRATION_COLS} FROM integrations WHERE token_hash=?1"), [hash], row_integration)
        .optional()
}
pub fn insert_integration(conn: &Connection, i: &Integration, token_hash: &str) -> DbResult<()> {
    conn.execute(
        "INSERT INTO integrations(id,name,token_hash,unmatched,delay_seconds,targets,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![i.id, i.name, token_hash, i.unmatched, i.delay_seconds, to_json(&i.targets), i.created_at],
    )?;
    Ok(())
}
/// Stores new integrations (each with the hash of its token) and changed ones, all or none.
pub fn import_integrations(conn: &Connection, new: &[(&Integration, String)], changed: &[Integration]) -> DbResult<()> {
    let tx = conn.unchecked_transaction()?;
    for (i, hash) in new {
        insert_integration(&tx, i, hash)?;
    }
    for i in changed {
        update_integration(&tx, i)?;
    }
    tx.commit()
}
/// From now on only the token with this hash is taken; everything else stays.
pub fn set_token(conn: &Connection, id: &str, token_hash: &str) -> DbResult<usize> {
    conn.execute("UPDATE integrations SET token_hash=?1 WHERE id=?2", params![token_hash, id])
}
/// Changes name, handling, delay and recipients; the token and the event counter stay.
pub fn update_integration(conn: &Connection, i: &Integration) -> DbResult<usize> {
    conn.execute(
        "UPDATE integrations SET name=?1, unmatched=?2, delay_seconds=?3, targets=?4 WHERE id=?5",
        params![i.name, i.unmatched, i.delay_seconds, to_json(&i.targets), i.id],
    )
}
/// Deletes an integration. Rules for it alone stay and fit nothing from then on; its name is kept
/// for them, so the web UI and exported files can say which one is missing.
pub fn delete_integration(conn: &Connection, id: &str) -> DbResult<usize> {
    let tx = conn.unchecked_transaction()?;
    let named: Option<String> =
        tx.query_row("SELECT name FROM integrations WHERE id=?1", [id], |r| r.get(0)).optional()?;
    let n = tx.execute("DELETE FROM integrations WHERE id=?1", [id])?;
    if let Some(name) = named {
        let mut gone = gone_sources(&tx)?;
        gone.insert(id.to_string(), name);
        let used: Vec<String> = {
            let mut st = tx.prepare("SELECT DISTINCT source FROM rules WHERE source<>''")?;
            let rows = st.query_map([], |r| r.get(0))?;
            rows.collect::<DbResult<_>>()?
        };
        gone.retain(|id, _| used.contains(id));
        kv_set(&tx, GONE_SOURCES, &serde_json::to_string(&gone).unwrap_or_default())?;
    }
    tx.commit()?;
    Ok(n)
}

const GONE_SOURCES: &str = "gone_sources";

/// Names of deleted integrations that rules still name, by id.
pub fn gone_sources(conn: &Connection) -> DbResult<BTreeMap<String, String>> {
    Ok(kv_get(conn, GONE_SOURCES)?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default())
}
pub fn touch_integration(conn: &Connection, id: &str, events: i64) -> DbResult<()> {
    conn.execute("UPDATE integrations SET last_seen=?1, events=events+?2 WHERE id=?3", params![now(), events, id])?;
    Ok(())
}

// ---- rules -----------------------------------------------------------------

/// Rules for monitoring events, in the order they are tried.
pub fn rules(conn: &Connection) -> DbResult<Vec<Rule>> {
    let mut st = conn.prepare(
        "SELECT id,pattern,title,message,severity,targets,tags,enabled,folder,name,source FROM rules ORDER BY position, created_at, id",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Rule {
            id: r.get(0)?,
            pattern: r.get(1)?,
            title: r.get(2)?,
            message: r.get(3)?,
            severity: r.get(4)?,
            targets: list_json(r.get(5)?),
            tags: list_json(r.get(6)?),
            enabled: r.get(7)?,
            folder: r.get(8)?,
            name: r.get(9)?,
            source: r.get(10)?,
        })
    })?;
    rows.collect()
}

/// Stores the rules for monitoring events as the complete list, in this order. Rules that are
/// kept keep their creation time.
pub fn save_rules(conn: &Connection, rules: &[Rule]) -> DbResult<()> {
    let tx = conn.unchecked_transaction()?;
    write_rules(&tx, rules)?;
    tx.commit()
}

fn write_rules(tx: &Connection, rules: &[Rule]) -> DbResult<()> {
    tx.execute("CREATE TEMP TABLE IF NOT EXISTS kept(id TEXT PRIMARY KEY)", [])?;
    tx.execute("DELETE FROM kept", [])?;
    {
        let mut keep = tx.prepare("INSERT OR IGNORE INTO kept(id) VALUES (?1)")?;
        for r in rules {
            keep.execute([&r.id])?;
        }
    }
    tx.execute("DELETE FROM rules WHERE id NOT IN (SELECT id FROM kept)", [])?;
    {
        let t = now();
        let mut put = tx.prepare(
            "INSERT INTO rules(id,pattern,title,message,severity,targets,tags,position,created_at,enabled,folder,name,source)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET pattern=excluded.pattern, title=excluded.title, message=excluded.message,
               severity=excluded.severity, targets=excluded.targets, tags=excluded.tags, position=excluded.position,
               enabled=excluded.enabled, folder=excluded.folder, name=excluded.name, source=excluded.source",
        )?;
        for (n, r) in rules.iter().enumerate() {
            put.execute(params![
                r.id,
                r.pattern,
                r.title,
                r.message,
                r.severity,
                to_json(&r.targets),
                to_json(&r.tags),
                n as i64,
                t,
                r.enabled,
                r.folder,
                r.name,
                r.source
            ])?;
        }
    }
    tx.execute("DROP TABLE kept", [])?;
    Ok(())
}

/// Rules of the silent alarm, in the order they are tried.
pub fn alarm_rules(conn: &Connection) -> DbResult<Vec<AlarmRule>> {
    let mut st = conn.prepare("SELECT rule FROM alarm_rules ORDER BY position, id")?;
    let rows = st.query_map([], |r| r.get::<_, String>(0))?;
    rows.map(|raw| raw.map(|raw| serde_json::from_str(&raw).unwrap_or_default())).collect()
}

/// Stores the rules of the silent alarm as the complete list, in this order.
pub fn save_alarm_rules(conn: &Connection, rules: &[AlarmRule]) -> DbResult<()> {
    let tx = conn.unchecked_transaction()?;
    write_alarm_rules(&tx, rules)?;
    tx.commit()
}

fn write_alarm_rules(conn: &Connection, rules: &[AlarmRule]) -> DbResult<()> {
    conn.execute("DELETE FROM alarm_rules", [])?;
    let mut put = conn.prepare("INSERT INTO alarm_rules(id, position, rule) VALUES (?1, ?2, ?3)")?;
    for (n, r) in rules.iter().enumerate() {
        put.execute(params![r.id, n as i64, serde_json::to_string(r).unwrap_or_default()])?;
    }
    Ok(())
}

/// Earlier states of a rule list kept per kind, to undo an import or a deletion.
pub const SNAPSHOTS_KEPT: usize = 10;

/// An earlier state of a rule list, without its rules.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub id: i64,
    pub created_at: i64,
    /// What was about to change the list: `import`, `delete`, `delete_shown`, `replace` or `restore`.
    pub trigger: String,
    pub actor: String,
    pub count: i64,
}

/// Keeps a state of a list (its rules as JSON) and drops the oldest beyond [`SNAPSHOTS_KEPT`].
pub fn save_snapshot(
    conn: &Connection,
    kind: &str,
    trigger: &str,
    actor: &str,
    count: usize,
    rules: &str,
) -> DbResult<i64> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO rule_snapshots(kind, created_at, trigger, actor, count, rules) VALUES (?1,?2,?3,?4,?5,?6)",
        params![kind, now(), trigger, actor, count as i64, rules],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "DELETE FROM rule_snapshots WHERE kind=?1 AND id NOT IN
           (SELECT id FROM rule_snapshots WHERE kind=?1 ORDER BY id DESC LIMIT ?2)",
        params![kind, SNAPSHOTS_KEPT as i64],
    )?;
    tx.commit()?;
    Ok(id)
}

/// The kept states of a list, newest first.
pub fn snapshots(conn: &Connection, kind: &str) -> DbResult<Vec<Snapshot>> {
    let mut st = conn
        .prepare("SELECT id, created_at, trigger, actor, count FROM rule_snapshots WHERE kind=?1 ORDER BY id DESC")?;
    let rows = st.query_map([kind], |r| {
        Ok(Snapshot { id: r.get(0)?, created_at: r.get(1)?, trigger: r.get(2)?, actor: r.get(3)?, count: r.get(4)? })
    })?;
    rows.collect()
}

/// The rules (as JSON) of a kept state.
pub fn snapshot_rules(conn: &Connection, kind: &str, id: i64) -> DbResult<Option<String>> {
    conn.query_row("SELECT rules FROM rule_snapshots WHERE kind=?1 AND id=?2", params![kind, id], |r| r.get(0))
        .optional()
}

/// Before 0.11 the rules of the silent alarm were part of the settings: move them to their table.
fn move_alarm_rules(conn: &Connection) -> DbResult<()> {
    let Some(serde_json::Value::Object(mut settings)) = load_settings_raw(conn)? else { return Ok(()) };
    let Some(old) = settings.remove("alarm_rules") else { return Ok(()) };
    let rules: Vec<AlarmRule> = serde_json::from_value(old).unwrap_or_default();
    write_alarm_rules(conn, &rules)?;
    conn.execute(
        "UPDATE kv SET value=?1 WHERE key='settings'",
        [serde_json::to_string(&settings).unwrap_or_default()],
    )?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn team(id: &str, shared: bool) -> Team {
        Team { id: id.into(), name: format!("Group {id}"), targets: vec!["host:PC-*".into()], shared }
    }

    /// Groups from 0.9 stay addressable for a connected provider; without a hub nothing is shared.
    #[test]
    fn approving_stores_message_and_rule_together_and_only_while_it_waits() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, false).unwrap();
        let put = |status: &str| {
            conn.execute("DELETE FROM incidents", []).unwrap();
            conn.execute(
                "INSERT INTO incidents(id,title,message,severity,targets,status,source,created_at,starts_at)
                 VALUES ('a','Old','m','error','[\"team:Desk\"]',?1,'z',1,1)",
                [status],
            )
            .unwrap();
            incident(&conn, "a").unwrap().unwrap()
        };
        let rule = [Rule { id: "r".into(), pattern: "x".into(), title: "New".into(), ..Default::default() }];
        for status in ["active", "resolved", "discarded"] {
            let next = Incident { title: "New".into(), ..put(status) };
            assert_eq!(approve(&conn, &next, "anna", Some(&rule)).unwrap(), 0, "{status}");
            assert_eq!(incident(&conn, "a").unwrap().unwrap().title, "Old");
            assert!(rules(&conn).unwrap().is_empty(), "no rule without the message");
        }
        let next = Incident { title: "New".into(), ..put("draft") };
        // A rule that cannot be stored holds the message back, too.
        conn.execute("ALTER TABLE rules RENAME TO away", []).unwrap();
        assert!(approve(&conn, &next, "anna", Some(&rule)).is_err());
        assert_eq!(incident(&conn, "a").unwrap().unwrap().status, "draft");
        conn.execute("ALTER TABLE away RENAME TO rules", []).unwrap();
        assert_eq!(approve(&conn, &next, "anna", Some(&rule)).unwrap(), 1);
        let now = incident(&conn, "a").unwrap().unwrap();
        assert_eq!(
            (now.status.as_str(), now.title.as_str(), now.approved_by.as_deref()),
            ("active", "New", Some("anna"))
        );
        assert_eq!(rules(&conn).unwrap().len(), 1);
    }

    #[test]
    fn a_new_address_replaces_the_old_one_and_an_import_is_all_or_nothing() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, false).unwrap();
        let source = |id: &str| Integration {
            id: id.into(),
            name: id.into(),
            unmatched: "draft".into(),
            delay_seconds: 0,
            targets: vec![],
            created_at: 1,
            last_seen: None,
            events: 0,
        };
        insert_integration(&conn, &source("a"), "old").unwrap();
        assert_eq!(set_token(&conn, "a", "new").unwrap(), 1);
        assert!(integration_by_hash(&conn, "old").unwrap().is_none());
        assert_eq!(integration_by_hash(&conn, "new").unwrap().unwrap().id, "a");
        let (b, c) = (source("b"), source("c"));
        assert!(import_integrations(&conn, &[(&b, "b".into()), (&c, "new".into())], &[]).is_err());
        assert_eq!(integrations(&conn).unwrap().len(), 1);
        import_integrations(&conn, &[(&b, "b".into())], &[Integration { delay_seconds: 9, ..source("a") }]).unwrap();
        assert_eq!(integration_by_hash(&conn, "new").unwrap().unwrap().delay_seconds, 9);
    }

    #[test]
    fn old_groups_are_shared_only_with_a_connected_hub() {
        for hub in [true, false] {
            let dir = std::env::temp_dir().join(format!("notiflag-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("db.sqlite");
            let path = path.to_str().unwrap();
            {
                // The table as 0.9 created it.
                let old = Connection::open(path).unwrap();
                old.execute_batch(
                    "CREATE TABLE teams(id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE,
                       targets TEXT NOT NULL, created_at INTEGER NOT NULL);
                     INSERT INTO teams VALUES('1','Finance','[\"host:PC-FIN-*\"]',1);",
                )
                .unwrap();
            }
            {
                let conn = open_for(path, hub).unwrap();
                assert_eq!(teams(&conn).unwrap()[0].shared, hub);
                save_team(&conn, &team("2", false)).unwrap();
            }
            // Only the first start decides: later ones share nothing on their own.
            let conn = open_for(path, true).unwrap();
            let shared: Vec<bool> = teams(&conn).unwrap().iter().map(|t| t.shared).collect();
            assert_eq!(shared, [hub, false]);
            drop(conn);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// A goodbye keeps the computer out of the overview until its next contact; older databases
    /// get the column.
    #[test]
    fn signing_off_until_the_next_contact() {
        let (dir, path) = temp_db();
        let conn = open(&path).unwrap();
        let seen = |at: i64| SeenClient {
            computer: "pc-1".into(),
            user: "CORP\\anna".into(),
            version: "0.13.0".into(),
            seen: at,
            ..Default::default()
        };
        record_clients(&conn, &[seen(100)]).unwrap();
        assert_eq!(computers(&conn, 0).unwrap()[0].signed_off_at, 0);
        sign_off(&conn, &[], "pc-1", "anna", "", 130).unwrap();
        let c = &computers(&conn, 0).unwrap()[0];
        assert!(crate::overdue::signed_off(c) && !crate::overdue::overdue(c, 1000, 5, 0));
        record_clients(&conn, &[seen(200)]).unwrap();
        let c = &computers(&conn, 0).unwrap()[0];
        assert_eq!((c.last_seen, c.signed_off_at), (200, 130));
        assert!(!crate::overdue::signed_off(c) && crate::overdue::overdue(c, 1000, 5, 0));
        drop(conn);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn contact(computer: &str, user: &str, seen: i64) -> SeenClient {
        SeenClient { computer: computer.into(), user: user.into(), seen, ..Default::default() }
    }

    /// On a terminal server every user has a client of their own: one goodbye ends one session.
    #[test]
    fn a_terminal_server_is_signed_off_with_its_last_user() {
        let conn = open(":memory:").unwrap();
        let t = now();
        let users = || -> Vec<String> { sessions(&conn, 0).unwrap().into_iter().map(|s| s.user).collect() };
        let ts = || computers(&conn, 0).unwrap().into_iter().find(|c| c.computer == "ts01").unwrap();
        record_clients(&conn, &[contact("ts01", "CORP\\Anna", t - 20), contact("ts01", "CORP\\Ben", t - 10)]).unwrap();
        sign_off(&conn, &[], "ts01", "CORP\\anna", "", t).unwrap();
        assert_eq!(users(), ["ben"]);
        assert!(crate::overdue::active(&ts(), t));
        // It fails now: listed once the time set is over.
        assert!(!crate::overdue::overdue(&ts(), t + 60, 5, 0));
        assert!(crate::overdue::overdue(&ts(), t + 300, 5, 0));
        // Without a user no session of somebody else ends.
        sign_off(&conn, &[], "ts01", "", "", t).unwrap();
        assert_eq!(users(), ["ben"]);
        assert!(crate::overdue::active(&ts(), t));
        sign_off(&conn, &[], "ts01", "ben", "", t).unwrap();
        assert!(users().is_empty() && !crate::overdue::active(&ts(), t));
    }

    /// Every way a computer goes and comes back, and what is known about it meanwhile.
    #[test]
    fn why_a_computer_is_away() {
        let conn = open(":memory:").unwrap();
        let t = now();
        let pc = || computers(&conn, 0).unwrap().into_iter().find(|c| c.computer == "pc-1").unwrap();
        for (n, reason) in ["signout", "shutdown", "sleep", ""].into_iter().enumerate() {
            let at = t + n as i64 * 100;
            record_clients(&conn, &[contact("pc-1", "anna", at)]).unwrap();
            assert!(!crate::overdue::signed_off(&pc()) && pc().off_reason.is_empty(), "back: {reason}");
            sign_off(&conn, &[], "pc-1", "anna", reason, at + 5).unwrap();
            assert!(crate::overdue::signed_off(&pc()));
            assert_eq!(pc().off_reason, reason);
            // A contact from before the goodbye that is stored late changes nothing.
            record_clients(&conn, &[contact("pc-1", "anna", at + 4)]).unwrap();
            assert_eq!(pc().off_reason, reason);
        }
        // Terminal server: the reason of the last session counts, an earlier one is not kept.
        record_clients(&conn, &[contact("pc-1", "anna", t + 900), contact("pc-1", "ben", t + 900)]).unwrap();
        sign_off(&conn, &[], "pc-1", "anna", "signout", t + 901).unwrap();
        assert!(!crate::overdue::signed_off(&pc()) && pc().off_reason.is_empty());
        sign_off(&conn, &[], "pc-1", "ben", "shutdown", t + 902).unwrap();
        assert_eq!(pc().off_reason, "shutdown");
    }

    #[test]
    fn first_contact_and_terminal_server() {
        let (dir, path) = temp_db();
        {
            // A computer from before 0.14.
            let old = Connection::open(&path).unwrap();
            old.execute_batch(
                "CREATE TABLE clients(computer TEXT PRIMARY KEY, user TEXT NOT NULL, last_seen INTEGER NOT NULL);
                 INSERT INTO clients VALUES('pc-old','anna',100);",
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        let of = |name: &str| computers(&conn, 0).unwrap().into_iter().find(|c| c.computer == name).unwrap();
        let ts = |seen, terminal| SeenClient { terminal, ..contact("ts01", "anna", seen) };
        record_clients(&conn, &[contact("pc-old", "anna", 200), ts(300, Some(true)), contact("pc-new", "ben", 400)])
            .unwrap();
        record_clients(&conn, &[contact("pc-new", "ben", 500), ts(600, None)]).unwrap();
        assert_eq!((of("pc-old").first_seen, of("ts01").first_seen, of("pc-new").first_seen), (0, 300, 400));
        assert_eq!(newest_computers(&conn, 0, 5).unwrap(), [("pc-new".into(), 400), ("ts01".into(), 300)]);
        assert_eq!(newest_computers(&conn, 350, 5).unwrap().len(), 1);
        // An older client says nothing and changes nothing; a newer one may take it back.
        assert!(of("ts01").terminal && !of("pc-new").terminal);
        record_clients(&conn, &[ts(700, Some(false))]).unwrap();
        assert!(!of("ts01").terminal);
        // One computer, whoever works on it.
        record_clients(&conn, &[SeenClient { user: "ben".into(), ..ts(800, Some(true)) }]).unwrap();
        assert_eq!(count_computers(&conn, 0).unwrap(), 3);
        drop(conn);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn contacts_still_waiting_count_at_a_goodbye() {
        let conn = open(":memory:").unwrap();
        let t = now();
        // First contact and goodbye before anything was stored: known, signed off, no session left.
        sign_off(&conn, &[contact("pc-1", "anna", t)], "pc-1", "anna", "", t).unwrap();
        assert!(crate::overdue::signed_off(&computers(&conn, 0).unwrap()[0]));
        assert!(sessions(&conn, 0).unwrap().is_empty());
        // A colleague whose first contact is still waiting is there.
        sign_off(&conn, &[contact("ts01", "anna", t), contact("ts01", "ben", t)], "ts01", "anna", "", t).unwrap();
        let ts = computers(&conn, 0).unwrap().into_iter().find(|c| c.computer == "ts01").unwrap();
        assert!(!crate::overdue::signed_off(&ts));
        // Somebody silent for longer than a running client ever is does not keep it signed in.
        record_clients(&conn, &[contact("ts02", "ben", t - alarm::ONLINE_SECONDS - 1)]).unwrap();
        sign_off(&conn, &[contact("ts02", "anna", t)], "ts02", "anna", "", t).unwrap();
        let ts = computers(&conn, 0).unwrap().into_iter().find(|c| c.computer == "ts02").unwrap();
        assert!(crate::overdue::signed_off(&ts));
    }

    fn temp_db() -> (std::path::PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("notiflag-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite").to_str().unwrap().to_string();
        (dir, path)
    }

    /// 0.10 kept the alarm rules in the settings and had no order or keywords for monitoring rules.
    #[test]
    fn rules_from_0_10_are_moved_and_keep_their_order() {
        let (dir, path) = temp_db();
        {
            let old = Connection::open(&path).unwrap();
            old.execute_batch(
                r#"CREATE TABLE kv(key TEXT PRIMARY KEY, value BLOB NOT NULL);
                   INSERT INTO kv VALUES('settings','{"name":"Acme","alarm_rules":[
                     {"id":"r1","name":"Council","enabled":true,"sources":["host:*"]},
                     {"id":"r2","name":"Front","enabled":false,"sources":["user:x"]}]}');
                   CREATE TABLE rules(id TEXT PRIMARY KEY, pattern TEXT NOT NULL, title TEXT NOT NULL,
                     message TEXT NOT NULL, severity TEXT NOT NULL, targets TEXT NOT NULL, created_at INTEGER NOT NULL);
                   INSERT INTO rules VALUES('b','db*','DB','','','[]',20),('a','mail*','Mail','','','[]',10),
                     ('c','web*','Web','','','[]',20);"#,
            )
            .unwrap();
        }
        {
            let conn = open(&path).unwrap();
            let moved = alarm_rules(&conn).unwrap();
            assert_eq!(moved.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Council", "Front"]);
            assert!(moved[0].enabled && !moved[1].enabled && moved[0].tags.is_empty());
            let settings = load_settings_raw(&conn).unwrap().unwrap();
            assert!(settings.get("alarm_rules").is_none() && settings["name"] == "Acme");
            let order: Vec<String> = rules(&conn).unwrap().into_iter().map(|r| r.id).collect();
            assert_eq!(order, ["a", "b", "c"], "oldest first, as before");
            save_alarm_rules(&conn, &moved[1..]).unwrap();
        }
        // Only the first start moves them: later starts keep what was stored since.
        let conn = open(&path).unwrap();
        assert_eq!(alarm_rules(&conn).unwrap().len(), 1);
        drop(conn);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_deleted_integration_leaves_its_rules_and_its_name() {
        let conn = open(":memory:").unwrap();
        let add = |id: &str, name: &str| {
            let i = Integration {
                id: id.into(),
                name: name.into(),
                unmatched: "draft".into(),
                delay_seconds: 0,
                targets: vec![],
                created_at: 0,
                last_seen: None,
                events: 0,
            };
            insert_integration(&conn, &i, id).unwrap();
        };
        add("a", "Zabbix");
        add("b", "PRTG");
        let own = Rule { id: "1".into(), name: "Mail".into(), source: "a".into(), ..Default::default() };
        save_rules(&conn, &[own.clone(), Rule { id: "2".into(), ..Default::default() }]).unwrap();
        assert_eq!(delete_integration(&conn, "b").unwrap(), 1);
        assert!(gone_sources(&conn).unwrap().is_empty(), "no rule names it");
        assert_eq!(delete_integration(&conn, "a").unwrap(), 1);
        assert_eq!(rules(&conn).unwrap()[0], own, "the rule stays as it was, for this source only");
        assert_eq!(gone_sources(&conn).unwrap().get("a").map(String::as_str), Some("Zabbix"));
        assert_eq!(delete_integration(&conn, "a").unwrap(), 0);
        assert_eq!(gone_sources(&conn).unwrap().len(), 1, "a second try changes nothing");
    }

    #[test]
    fn rule_lists_are_stored_in_their_order() {
        let conn = open(":memory:").unwrap();
        let rule = |id: &str| Rule {
            id: id.into(),
            pattern: id.into(),
            title: "t".into(),
            tags: vec![id.into()],
            ..Default::default()
        };
        save_rules(&conn, &[rule("a"), rule("b"), rule("c")]).unwrap();
        let created: Vec<i64> = {
            let mut st = conn.prepare("SELECT created_at FROM rules ORDER BY id").unwrap();
            st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
        };
        save_rules(&conn, &[rule("c"), rule("a")]).unwrap();
        let stored = rules(&conn).unwrap();
        assert_eq!(stored.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["c", "a"]);
        assert_eq!(stored[0].tags, ["c"]);
        let kept: i64 = conn.query_row("SELECT created_at FROM rules WHERE id='a'", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, created[0], "a rule that stays keeps its creation time");
        let alarm = |name: &str| AlarmRule { id: name.into(), name: name.into(), ..Default::default() };
        save_alarm_rules(&conn, &[alarm("y"), alarm("x")]).unwrap();
        assert_eq!(alarm_rules(&conn).unwrap().iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["y", "x"]);
        save_alarm_rules(&conn, &[]).unwrap();
        assert!(alarm_rules(&conn).unwrap().is_empty());
    }

    #[test]
    fn the_last_states_of_each_list_are_kept() {
        let conn = open(":memory:").unwrap();
        for n in 0..SNAPSHOTS_KEPT + 3 {
            save_snapshot(&conn, "alarm", "import", "anna", n, &format!("[{n}]")).unwrap();
        }
        let other = save_snapshot(&conn, "monitoring", "delete", "api", 1, "[\"m\"]").unwrap();
        let kept = snapshots(&conn, "alarm").unwrap();
        assert_eq!(kept.len(), SNAPSHOTS_KEPT, "the oldest go");
        assert_eq!(kept[0].count, (SNAPSHOTS_KEPT + 2) as i64, "newest first");
        assert_eq!((kept[0].trigger.as_str(), kept[0].actor.as_str()), ("import", "anna"));
        assert_eq!(snapshot_rules(&conn, "alarm", kept[0].id).unwrap().unwrap(), format!("[{}]", SNAPSHOTS_KEPT + 2));
        assert_eq!(snapshots(&conn, "monitoring").unwrap().len(), 1, "each kind keeps its own");
        assert!(snapshot_rules(&conn, "alarm", other).unwrap().is_none(), "a state belongs to its kind");
    }

    pub(crate) fn message(id: &str, status: &str, source: &str) -> Incident {
        Incident {
            id: id.into(),
            title: id.into(),
            message: String::new(),
            severity: "error".into(),
            targets: vec!["team:ALT".into(), "host:PC-9".into()],
            status: status.into(),
            source: source.into(),
            ext_key: Some(id.into()),
            created_at: now(),
            starts_at: now(),
            ends_at: None,
            resolved_at: (status == "resolved").then(now),
            created_by: String::new(),
            approved_by: None,
            resolved_by: None,
            alarm: None,
        }
    }

    /// One database with the group "Alt" named in every place, and what memory holds of it.
    fn group_in_use() -> (Connection, Team, TeamUsers) {
        let conn = open(":memory:").unwrap();
        let old = Team { name: "Alt".into(), ..team("1", true) };
        save_team(&conn, &old).unwrap();
        let named = || vec!["team:Alt".to_string()];
        let users = TeamUsers {
            settings: Settings { alarm_targets: named(), ..Settings::default() },
            alarm_rules: vec![AlarmRule { id: "a".into(), targets: named(), ..Default::default() }],
            monitoring_rules: vec![Rule { id: "m".into(), targets: named(), ..Default::default() }],
        };
        save_settings(&conn, &users.settings).unwrap();
        save_alarm_rules(&conn, &users.alarm_rules).unwrap();
        save_rules(&conn, &users.monitoring_rules).unwrap();
        let integration = Integration {
            id: "i".into(),
            name: "Zabbix".into(),
            unmatched: "publish".into(),
            delay_seconds: 0,
            targets: named(),
            created_at: 0,
            last_seen: None,
            events: 0,
        };
        insert_integration(&conn, &integration, "hash").unwrap();
        for (id, status) in [("running", "active"), ("held", "draft"), ("over", "resolved")] {
            insert_incident(&conn, &message(id, status, "manual")).unwrap();
        }
        let plan = AlarmPlan {
            targets: named(),
            fallback_targets: named(),
            escalation: vec![EscalationStep { minutes: 1, all: false, targets: named() }],
            ..Default::default()
        };
        let alarm = AlarmState { plan: Some(plan), ..Default::default() };
        insert_incident(&conn, &Incident { alarm: Some(alarm), ..message("alarm", "active", "alarm") }).unwrap();
        (conn, old, users)
    }

    #[test]
    fn a_renamed_group_is_followed_everywhere() {
        let (conn, old, users) = group_in_use();
        let renamed = Team { name: "Neu".into(), ..old.clone() };
        set_favourites(&conn, &["ou:OU=x".into(), "team:ALT".into()]).unwrap();
        let (all, users) = save_team_everywhere(&conn, &renamed, Some("Alt"), &users).unwrap();
        assert_eq!(all[0].name, "Neu");
        assert_eq!(users.settings.alarm_targets, ["team:Neu"]);
        assert_eq!(alarm_rules(&conn).unwrap()[0].targets, ["team:Neu"]);
        assert_eq!(rules(&conn).unwrap(), users.monitoring_rules);
        assert_eq!(rules(&conn).unwrap()[0].targets, ["team:Neu"]);
        assert_eq!(integrations(&conn).unwrap()[0].targets, ["team:Neu"]);
        assert_eq!(favourites(&conn).unwrap(), ["ou:OU=x", "team:Neu"]);
        let targets = |id: &str| incident(&conn, id).unwrap().unwrap().targets;
        for id in ["running", "held", "alarm"] {
            assert_eq!(targets(id), ["team:Neu", "host:PC-9"], "{id}");
        }
        assert_eq!(targets("over"), ["team:ALT", "host:PC-9"], "the history stays as it was");
        let plan = incident(&conn, "alarm").unwrap().unwrap().alarm.unwrap().plan.unwrap();
        assert_eq!([&plan.targets, &plan.fallback_targets, &plan.escalation[0].targets], [&["team:Neu"]; 3]);
        // The names from before stay known for the hub, also after a second change.
        let again = Team { name: "Drei".into(), ..old };
        save_team_everywhere(&conn, &again, Some("Neu"), &users).unwrap();
        assert_eq!(former_targets(&conn, "running").unwrap(), ["team:ALT", "team:Neu"]);
        assert!(former_targets(&conn, "over").unwrap().is_empty());
    }

    #[test]
    fn a_deleted_group_takes_its_star_along() {
        let conn = open(":memory:").unwrap();
        save_team(&conn, &team("1", false)).unwrap();
        set_favourites(&conn, &["ou:OU=x".into(), "team:group 1".into(), "team:Group 2".into()]).unwrap();
        assert_eq!(delete_team(&conn, "1").unwrap(), 1);
        assert_eq!(favourites(&conn).unwrap(), ["ou:OU=x", "team:Group 2"]);
        assert_eq!(delete_team(&conn, "1").unwrap(), 0);
    }

    /// A database of 0.13: its messages were never counted, so none of them claims a number.
    #[test]
    fn messages_from_before_the_count_have_no_number() {
        let (dir, path) = temp_db();
        {
            let conn = open(&path).unwrap();
            conn.execute_batch("ALTER TABLE incidents DROP COLUMN reached; DROP TABLE delivered;").unwrap();
            conn.execute(
                "INSERT INTO incidents(id,title,message,severity,status,created_at,starts_at)
                 VALUES('old','t','','error','active',1,1)",
                [],
            )
            .unwrap();
        }
        let conn = open(&path).unwrap();
        insert_incident(&conn, &message("new", "active", "manual")).unwrap();
        let counting = save_delivered(&conn, &[("old".into(), [1; 16]), ("new".into(), [2; 16])]).unwrap();
        assert_eq!(counting, HashSet::from(["new".to_string()]));
        resolve_incident(&conn, "old", "admin").unwrap();
        save_delivered(&conn, &[]).unwrap();
        assert_eq!(reached(&conn).unwrap(), HashMap::from([("new".to_string(), 1)]));
        assert_eq!(live_incidents(&conn, 60).unwrap().len(), 2, "both go on as before");
        drop(conn);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_message_called_off_before_it_began_is_never_seen() {
        let conn = open(":memory:").unwrap();
        let t = now();
        let planned = |id: &str, starts_at: i64, ends_at: Option<i64>| {
            insert_incident(&conn, &Incident { starts_at, ends_at, ..message(id, "active", "manual") }).unwrap();
        };
        let live = || -> Vec<String> {
            live_incidents(&conn, 60).unwrap().into_iter().map(|i| format!("{} {}", i.id, i.status)).collect()
        };
        planned("later", t + 3600, None);
        assert!(live().is_empty());
        resolve_incident(&conn, "later", "anna").unwrap();
        assert!(live().is_empty(), "never shown, so no all-clear");
        assert_eq!(incident(&conn, "later").unwrap().unwrap().status, "resolved", "the history has it");
        planned("begun", t - 10, None);
        assert_eq!(live(), ["begun active"]);
        resolve_incident(&conn, "begun", "anna").unwrap();
        assert_eq!(live(), ["begun resolved"]);
        planned("window", t - 20, Some(t - 5));
        housekeeping(&conn, 90).unwrap();
        assert!(live().contains(&"window resolved".to_string()), "ended by the schedule");
    }

    /// An error on the way leaves everything as it was.
    #[test]
    fn a_group_is_renamed_as_a_whole_or_not_at_all() {
        let (conn, old, users) = group_in_use();
        conn.execute_batch(
            "CREATE TRIGGER broken BEFORE UPDATE ON incidents WHEN old.id='alarm' BEGIN SELECT RAISE(ABORT,'broken'); END;",
        )
        .unwrap();
        let renamed = Team { name: "Neu".into(), ..old };
        assert!(save_team_everywhere(&conn, &renamed, Some("Alt"), &users).is_err());
        assert_eq!(teams(&conn).unwrap()[0].name, "Alt");
        assert_eq!(load_settings_raw(&conn).unwrap().unwrap()["alarm_targets"][0], "team:Alt");
        assert_eq!(alarm_rules(&conn).unwrap(), users.alarm_rules);
        assert_eq!(rules(&conn).unwrap(), users.monitoring_rules);
        assert_eq!(integrations(&conn).unwrap()[0].targets, ["team:Alt"]);
        assert_eq!(incident(&conn, "running").unwrap().unwrap().targets[0], "team:ALT");
    }

    #[test]
    fn sharing_is_stored() {
        let conn = open(":memory:").unwrap();
        save_team(&conn, &team("1", true)).unwrap();
        assert!(teams(&conn).unwrap()[0].shared);
        save_team(&conn, &team("1", false)).unwrap();
        assert!(!teams(&conn).unwrap()[0].shared);
    }

    /// An alarm open during the update must not look as if nobody was online.
    #[test]
    fn sessions_start_from_the_computers_known_so_far() {
        let dir = std::env::temp_dir().join(format!("notiflag-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("db.sqlite");
        let path = path.to_str().unwrap();
        {
            let conn = open(path).unwrap();
            conn.execute_batch(
                "DROP TABLE sessions; INSERT INTO clients(computer,user,last_seen,version,entra_oid) VALUES('pc-1','CORP\\Anna',100,'0.9.0','o1');",
            )
            .unwrap();
        }
        let conn = open(path).unwrap();
        let list = sessions(&conn, 0).unwrap();
        assert_eq!(
            (list[0].computer.as_str(), list[0].user.as_str(), list[0].entra_oid.as_str()),
            ("pc-1", "anna", "o1")
        );
        record_clients(&conn, &[]).unwrap();
        assert!(sessions(&conn, 0).unwrap().is_empty(), "old sessions are forgotten");
        drop(conn);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
