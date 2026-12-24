//! Inbound log of the monitoring integrations: what came in, from which integration, and what
//! became of it, above all when no rule fitted and the alert was dropped.
//!
//! - Only admins see it, and it stays on this server (the uplink to a hub never reads it).
//! - Received data can name people: entries are deleted after `inbound_log_days` (0 = no log)
//!   and beyond `inbound_log_max` entries, oldest first.
//! - Tokens, passwords and the like are removed before anything is stored; request headers are
//!   never stored at all.
//! - The same thing again within [`MERGE_SECONDS`] raises the count of its entry instead of adding
//!   one, so a flood of bad requests from outside stays one line.
//! - A failure here never stops an alert: callers log it and go on.

use crate::hooks::{Decision, Event};
use crate::store::{now, DbResult};
use rusqlite::{params, params_from_iter, types::Value as Sql, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

/// Within this many seconds, the same thing again is counted on its entry.
pub const MERGE_SECONDS: i64 = 60;
/// Received data is kept up to this many characters per entry.
const PAYLOAD_MAX: usize = 8000;
/// Data that is not understood, or comes without a valid token, is kept shorter.
const REJECTED_MAX: usize = 2000;
/// At most this many entries per request to the list.
pub const LIST_MAX: usize = 50_000;

/// What is removed: keys that contain one of these words, and in texts the value after them.
const SECRET_WORDS: [&str; 14] = [
    "password",
    "passwd",
    "pwd",
    "secret",
    "token",
    "authorization",
    "api_key",
    "apikey",
    "api-key",
    "access_key",
    "private_key",
    "cookie",
    "credential",
    "signature",
];
const REMOVED: &str = "[removed]";

/// One entry to store. `event` and `decision` are missing for requests that were refused or
/// held no event.
pub struct New<'a> {
    pub integration: &'a str,
    pub integration_name: &'a str,
    /// rule, published, draft, dropped, cancelled, duplicate, resolved, recovery_none,
    /// rejected or unrecognized.
    pub result: &'a str,
    /// Why a request was refused or held nothing (`token`, `unreadable`, `no_event`).
    pub reason: &'a str,
    pub format: &'a str,
    pub event: Option<&'a Event>,
    pub decision: Option<&'a Decision>,
    /// The received data, already cleaned (see [`clean_json`] and [`clean_body`]).
    pub payload: &'a str,
}

/// One line of the list.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: i64,
    pub seq: i64,
    pub at: i64,
    pub last_at: i64,
    pub count: i64,
    pub integration: String,
    pub integration_name: String,
    pub result: String,
    pub reason: String,
    pub key: String,
    pub host: String,
    pub service: String,
    pub title: String,
    pub severity: String,
    pub problem: Option<bool>,
    pub rule: String,
    pub incident: String,
}

const COLS: &str = "id, seq, at, last_at, count, integration, integration_name, result, reason, key, host, \
                    service, title, severity, problem, rule, incident";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: r.get(0)?,
        seq: r.get(1)?,
        at: r.get(2)?,
        last_at: r.get(3)?,
        count: r.get(4)?,
        integration: r.get(5)?,
        integration_name: r.get(6)?,
        result: r.get(7)?,
        reason: r.get(8)?,
        key: r.get(9)?,
        host: r.get(10)?,
        service: r.get(11)?,
        title: r.get(12)?,
        severity: r.get(13)?,
        problem: r.get::<_, Option<i64>>(14)?.map(|p| p != 0),
        rule: r.get(15)?,
        incident: r.get(16)?,
    })
}

/// Stores an entry, or counts it on the same one from the last [`MERGE_SECONDS`]. Does nothing
/// when the log is off (`days` 0).
pub fn record(conn: &Connection, days: i64, max: i64, e: &New) -> DbResult<()> {
    if days <= 0 {
        return Ok(());
    }
    let now = now();
    let empty = String::new();
    let (key, host, service, title, severity, problem) = match e.event {
        Some(ev) => (&ev.key, &ev.host, &ev.service, &ev.title, &ev.severity, Some(ev.problem as i64)),
        None => (&empty, &empty, &empty, &empty, &empty, None),
    };
    let rule = e.decision.and_then(|d| d.rule.clone()).unwrap_or_default();
    let incident = e.decision.and_then(|d| d.incident.clone()).unwrap_or_default();
    let path = e.decision.map(|d| Value::from(d.path.clone()).to_string()).unwrap_or_else(|| "[]".into());
    let tx = conn.unchecked_transaction()?;
    let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM inbound_log", [], |r| r.get(0))?;
    let merged = tx.execute(
        "UPDATE inbound_log SET count=count+1, last_at=?1, seq=?2, payload=?3, path=?4, rule=?5, incident=?6,
           severity=?7
         WHERE id=(SELECT id FROM inbound_log WHERE integration=?8 AND key=?9 AND result=?10 AND reason=?11
                   AND host=?12 AND service=?13 AND title=?14 AND last_at>=?15 ORDER BY id DESC LIMIT 1)",
        params![
            now,
            seq,
            e.payload,
            path,
            rule,
            incident,
            severity,
            e.integration,
            key,
            e.result,
            e.reason,
            host,
            service,
            title,
            now - MERGE_SECONDS
        ],
    )?;
    if merged == 0 {
        tx.execute(
            "INSERT INTO inbound_log(seq, at, last_at, count, integration, integration_name, result, reason, key,
               host, service, title, severity, problem, rule, incident, format, path, payload)
             VALUES (?1,?2,?2,1,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
            params![
                seq,
                now,
                e.integration,
                e.integration_name,
                e.result,
                e.reason,
                key,
                host,
                service,
                title,
                severity,
                problem,
                rule,
                incident,
                e.format,
                path,
                e.payload
            ],
        )?;
        // Now and then right away, otherwise in the housekeeping (see [`trim`]).
        if tx.last_insert_rowid() % 100 == 0 {
            trim(&tx, days, max)?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Deletes entries older than `days` (all with 0) and beyond the newest `max`.
pub fn trim(conn: &Connection, days: i64, max: i64) -> DbResult<usize> {
    if days <= 0 {
        return conn.execute("DELETE FROM inbound_log", []);
    }
    let old = conn.execute("DELETE FROM inbound_log WHERE last_at<?1", [now() - days * 86_400])?;
    let over = conn.execute(
        "DELETE FROM inbound_log WHERE id <= (SELECT id FROM inbound_log ORDER BY id DESC LIMIT 1 OFFSET ?1)",
        [max.max(1)],
    )?;
    Ok(old + over)
}

/// What the list shows.
#[derive(Default)]
pub struct Filter {
    /// Only entries that changed after this (the `seq` of the last answer): for live updates.
    pub since: i64,
    pub integration: Option<String>,
    pub results: Vec<String>,
    pub text: String,
    pub limit: usize,
}

/// Entries, last changed first, and the highest `seq` of the whole log.
pub fn list(conn: &Connection, f: &Filter) -> DbResult<(Vec<Entry>, i64)> {
    let mut sql = format!("SELECT {COLS} FROM inbound_log WHERE seq>?1");
    let mut args: Vec<Sql> = vec![Sql::Integer(f.since)];
    if let Some(i) = &f.integration {
        args.push(Sql::Text(i.clone()));
        sql += &format!(" AND integration=?{}", args.len());
    }
    if !f.results.is_empty() {
        let mut marks = Vec::new();
        for r in &f.results {
            args.push(Sql::Text(r.clone()));
            marks.push(format!("?{}", args.len()));
        }
        sql += &format!(" AND result IN ({})", marks.join(","));
    }
    let text = f.text.trim();
    if !text.is_empty() {
        let like = format!("%{}%", text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        args.push(Sql::Text(like));
        let n = args.len();
        sql += &format!(
            " AND (host LIKE ?{n} ESCAPE '\\' OR service LIKE ?{n} ESCAPE '\\' OR title LIKE ?{n} ESCAPE '\\'
               OR key LIKE ?{n} ESCAPE '\\' OR integration_name LIKE ?{n} ESCAPE '\\')"
        );
    }
    sql += &format!(" ORDER BY seq DESC LIMIT {}", f.limit.clamp(1, LIST_MAX));
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(args), row)?.collect::<DbResult<Vec<_>>>()?;
    let seq = conn.query_row("SELECT COALESCE(MAX(seq), 0) FROM inbound_log", [], |r| r.get(0))?;
    Ok((rows, seq))
}

/// One entry with the received data and the steps of the decision.
pub fn detail(conn: &Connection, id: i64) -> DbResult<Option<Value>> {
    conn.query_row(&format!("SELECT {COLS}, format, path, payload FROM inbound_log WHERE id=?1"), [id], |r| {
        let mut v = serde_json::to_value(row(r)?).unwrap_or_default();
        v["format"] = Value::from(r.get::<_, String>(17)?);
        v["path"] = serde_json::from_str(&r.get::<_, String>(18)?).unwrap_or_default();
        v["payload"] = Value::from(r.get::<_, String>(19)?);
        Ok(v)
    })
    .optional()
}

pub fn clear(conn: &Connection) -> DbResult<usize> {
    conn.execute("DELETE FROM inbound_log", [])
}

// ---- cleaning ----------------------------------------------------------------------------

fn secret_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    key == "auth" || key == "pass" || SECRET_WORDS.iter().any(|w| key.contains(w))
}

/// Takes secrets out of a text: the token of the request, the value after `Bearer`/`Basic` and
/// after a secret word with `=` or `:` (`password=…`, `"token": "…"`).
pub fn clean_text(text: &str, token: &str) -> String {
    let mut s = if token.len() >= 8 { text.replace(token, REMOVED) } else { text.to_string() };
    // Lower case for searching only: ASCII keeps every byte where it is.
    let ends = |c: u8| c.is_ascii_whitespace() || matches!(c, b'"' | b'\'' | b'&' | b',' | b';' | b'<' | b'}' | b')');
    for word in ["bearer ", "basic "].iter().copied().chain(SECRET_WORDS) {
        let mut from = 0;
        loop {
            let lower = s.to_ascii_lowercase();
            let Some(found) = lower[from..].find(word) else { break };
            let mut at = from + found + word.len();
            let bytes = lower.as_bytes();
            if !word.ends_with(' ') {
                // Rest of the key (`password_hash`), closing quote, spaces, then `=` or `:`.
                while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_' || bytes[at] == b'-')
                {
                    at += 1;
                }
                while at < bytes.len() && matches!(bytes[at], b'"' | b'\'' | b' ') {
                    at += 1;
                }
                if at >= bytes.len() || !matches!(bytes[at], b'=' | b':') {
                    from = at.max(from + found + 1);
                    continue;
                }
                at += 1;
                while at < bytes.len() && matches!(bytes[at], b'"' | b'\'' | b' ') {
                    at += 1;
                }
            }
            let mut end = at;
            while end < bytes.len() && !ends(bytes[end]) {
                end += 1;
            }
            if end > at && &s[at..end] != REMOVED {
                s.replace_range(at..end, REMOVED);
                from = at + REMOVED.len();
            } else {
                from = end.max(from + found + 1);
            }
            if from >= s.len() {
                break;
            }
        }
    }
    s
}

fn clean_value(v: &mut Value, token: &str) {
    match v {
        Value::Object(map) => {
            for (k, item) in map.iter_mut() {
                if secret_key(k) && !matches!(item, Value::Null | Value::Bool(_)) {
                    *item = Value::from(REMOVED);
                } else {
                    clean_value(item, token);
                }
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|item| clean_value(item, token)),
        Value::String(s) => *s = clean_text(s, token),
        _ => {}
    }
}

fn clip(s: String, max: usize) -> String {
    if s.chars().count() <= max {
        return s;
    }
    let mut out: String = s.chars().take(max).collect();
    out.push_str("\n…");
    out
}

/// Received data that could be read, cleaned and as indented JSON.
pub fn clean_json(v: &Value, token: &str) -> String {
    let mut v = v.clone();
    clean_value(&mut v, token);
    clip(serde_json::to_string_pretty(&v).unwrap_or_default(), PAYLOAD_MAX)
}

/// Received data that could not be read, or came without a valid token: cleaned text, shorter.
pub fn clean_body(body: &[u8], token: &str) -> String {
    let text: String = String::from_utf8_lossy(body).chars().filter(|c| !c.is_control() || *c == '\n').collect();
    clip(clean_text(&text, token), REJECTED_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn secrets_are_removed() {
        let token = "abcdefghijklmnopqrstuvwxyz012345";
        let v = json!({
            "host": "mail01", "token": "x", "Password": 12, "nested": {"api_key": "k", "AuthorizationHeader": "Basic Zm9v"},
            "message": format!("call https://x/api/hooks/{token} with Authorization: Bearer eyJhbGciOi and password=geheim&user=a"),
            "list": ["secret: s3cr3t", "ok"], "enabled": true
        });
        let out = clean_json(&v, token);
        for gone in [token, "eyJhbGciOi", "geheim", "s3cr3t", "Zm9v", "\"k\"", ": 12"] {
            assert!(!out.contains(gone), "{gone} in {out}");
        }
        for kept in ["mail01", "user=a", "\"ok\"", "\"enabled\": true", "with Authorization"] {
            assert!(out.contains(kept), "{kept} missing in {out}");
        }
        assert_eq!(clean_text("Token: abc def", ""), "Token: [removed] def");
        assert_eq!(clean_text("no secrets here: tokens are fine", ""), "no secrets here: tokens are fine");
        let body = clean_body(b"<x><Password>p1</Password>\x07 token=t2</x>", "");
        assert!(!body.contains("t2") && !body.contains('\x07'), "{body}");
    }

    fn event(key: &str, problem: bool) -> Event {
        Event {
            key: key.into(),
            problem,
            title: format!("Title {key}"),
            message: String::new(),
            severity: "error".into(),
            host: "h".into(),
            service: "s".into(),
        }
    }

    #[test]
    fn the_same_again_is_counted_and_old_entries_go() {
        let conn = crate::store::open(":memory:").unwrap();
        let e = event("h/s", true);
        let d = Decision { outcome: "ignored", result: "dropped", rule: None, incident: None, path: vec![] };
        let new = |result| New {
            integration: "i1",
            integration_name: "Zabbix",
            result,
            reason: "",
            format: "generic",
            event: Some(&e),
            decision: Some(&d),
            payload: "{}",
        };
        for _ in 0..3 {
            record(&conn, 7, 100, &new("dropped")).unwrap();
        }
        record(&conn, 7, 100, &new("draft")).unwrap();
        let (rows, seq) = list(&conn, &Filter { limit: 50, ..Filter::default() }).unwrap();
        assert_eq!(
            rows.iter().map(|r| (r.result.as_str(), r.count)).collect::<Vec<_>>(),
            [("draft", 1), ("dropped", 3)]
        );
        assert_eq!(seq, 4);
        // Live: only what changed after the last answer.
        record(&conn, 7, 100, &new("dropped")).unwrap();
        let (changed, _) = list(&conn, &Filter { since: seq, limit: 50, ..Filter::default() }).unwrap();
        assert_eq!(changed.iter().map(|r| r.count).collect::<Vec<_>>(), [4]);
        // Filters.
        let only = |results: &[&str], text: &str| {
            let f = Filter {
                results: results.iter().map(|r| r.to_string()).collect(),
                text: text.into(),
                limit: 50,
                ..Filter::default()
            };
            list(&conn, &f).unwrap().0.len()
        };
        assert_eq!(
            (only(&["dropped"], ""), only(&[], "zabb"), only(&[], "100%"), only(&[], "Title h/s")),
            (1, 2, 0, 2)
        );
        assert!(detail(&conn, rows[0].id).unwrap().unwrap()["payload"] == "{}");
        // Off: nothing is stored, and the housekeeping empties the log.
        record(&conn, 0, 100, &new("rule")).unwrap();
        assert_eq!(list(&conn, &Filter { limit: 50, ..Filter::default() }).unwrap().0.len(), 2);
        assert_eq!(trim(&conn, 7, 1).unwrap(), 1);
        assert_eq!(trim(&conn, 0, 100).unwrap(), 1);
    }
}
