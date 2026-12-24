//! "Make a rule from it": a monitoring rule proposed from an entry of the inbound log or from a
//! message waiting for approval, and the trial against the latest events before it is saved.
//!
//! Nothing is saved here: the web UI fills the rule form with the proposal, and the rule is only
//! stored when the admin saves it.

use crate::hooks::{self, Event};
use crate::rulesets::{Kind, Monitoring};
use crate::store::{self, Rule};
use crate::{admin, bad, internal, Api, App};
use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The trial looks at this many of the latest problem events in the inbound log.
pub const TRIAL_EVENTS: i64 = 1000;
/// A pattern is at most this long (as in the rule form).
const PATTERN_MAX: usize = 200;

/// One way to write the pattern for an event.
#[derive(Serialize, Debug, PartialEq)]
pub struct Choice {
    /// `exact` (this service on this host), `host` (every service of this host), `service`
    /// (this service on every host) or `title` (events with this title).
    pub kind: &'static str,
    pub pattern: String,
}

/// Up to [`PATTERN_MAX`] characters; a longer text is cut and ends in `*`, so it still fits.
fn fit(text: &str) -> String {
    if text.chars().count() <= PATTERN_MAX {
        return text.to_string();
    }
    text.chars().take(PATTERN_MAX - 1).chain(['*']).collect()
}

/// The patterns to choose from, most precise first. Rules compare with "host/service", the key
/// and the title (see [`hooks::find_rule_at`]): the title is a choice whenever there is one, the key
/// only stands in for it when there is nothing else.
pub fn choices(host: &str, service: &str, title: &str, key: &str) -> Vec<Choice> {
    // A line break cannot be part of a pattern (the form keeps it on one line).
    let one = |s: &str| s.trim().replace(['\r', '\n'], " ");
    let (host, service, title, key) = (one(host), one(service), one(title), one(key));
    let mut out = Vec::new();
    if !host.is_empty() && !service.is_empty() {
        out.push(Choice { kind: "exact", pattern: fit(&format!("{host}/{service}")) });
    }
    if !host.is_empty() {
        out.push(Choice { kind: "host", pattern: fit(&format!("{host}/*")) });
    }
    if !service.is_empty() {
        out.push(Choice { kind: "service", pattern: fit(&format!("*/{service}")) });
    }
    // Events with this title, from any host: one title often stands for one kind of problem.
    let text = if !title.is_empty() {
        title
    } else if out.is_empty() {
        key
    } else {
        String::new()
    };
    if !text.is_empty() {
        out.push(Choice { kind: "title", pattern: fit(&text) });
    }
    out
}

/// What a rule with `pattern` would have done with the latest events.
#[derive(Serialize, Debug, PartialEq, Default)]
pub struct Trial {
    /// Problem events looked at (at most [`TRIAL_EVENTS`]).
    pub checked: usize,
    /// Of these, the ones the pattern fits.
    pub matched: usize,
    /// Of the fitting ones, those a rule further up takes first (the first fitting rule wins).
    pub earlier: usize,
    /// The place the rule would have in the list, from 1.
    pub position: usize,
}

/// Tries `pattern` at `position` (from 0) of `rules` on `events` (each with the id of its
/// integration), the way [`hooks::apply`] does.
pub fn trial(rules: &[Rule], position: usize, pattern: &str, events: &[(String, Event)]) -> Trial {
    let above = &rules[..position.min(rules.len())];
    let probe = [Rule { pattern: pattern.to_string(), ..Default::default() }];
    let mut t = Trial { checked: events.len(), position: above.len() + 1, ..Default::default() };
    for (from, e) in events {
        if hooks::find_rule_at(&probe, from, e).is_some() {
            t.matched += 1;
            if hooks::find_rule_at(above, from, e).is_some() {
                t.earlier += 1;
            }
        }
    }
    t
}

/// The latest problem events of the inbound log, newest first, each with the id of its
/// integration. `source`: only those of this integration, empty for all.
pub fn recent_events(conn: &Connection, source: &str, limit: i64) -> rusqlite::Result<Vec<(String, Event)>> {
    let mut st = conn.prepare(
        "SELECT key, title, severity, host, service, integration FROM inbound_log
         WHERE problem=1 AND (?1='' OR integration=?1) ORDER BY seq DESC LIMIT ?2",
    )?;
    let rows = st.query_map(rusqlite::params![source, limit], |r| {
        let event = Event {
            key: r.get(0)?,
            problem: true,
            title: r.get(1)?,
            message: String::new(),
            severity: r.get(2)?,
            host: r.get(3)?,
            service: r.get(4)?,
        };
        Ok((r.get(5)?, event))
    })?;
    rows.collect()
}

/// What an event looked like, from the inbound log (`host`, `service`, `title`, `key`,
/// `severity`, `integration`).
struct Seen {
    /// The id of the integration.
    source: String,
    key: String,
    title: String,
    severity: String,
    host: String,
    service: String,
    integration_name: String,
}

impl Seen {
    fn event(self) -> Event {
        Event {
            key: self.key,
            problem: true,
            title: self.title,
            message: String::new(),
            severity: self.severity,
            host: self.host,
            service: self.service,
        }
    }
}

fn seen(conn: &Connection, sql: &str, arg: &dyn rusqlite::ToSql) -> rusqlite::Result<Option<Seen>> {
    conn.query_row(sql, [arg], |r| {
        Ok(Seen {
            key: r.get(0)?,
            title: r.get(1)?,
            severity: r.get(2)?,
            host: r.get(3)?,
            service: r.get(4)?,
            integration_name: r.get(5)?,
            source: r.get(6)?,
        })
    })
    .optional()
}

const SEEN_COLS: &str = "key, title, severity, host, service, integration_name, integration";

#[derive(Deserialize, Default)]
pub struct SuggestQuery {
    /// An entry of the inbound log.
    inbound: Option<i64>,
    /// A message from a monitoring integration, mostly one waiting for approval.
    incident: Option<String>,
}

/// GET /api/admin/rules/suggest?inbound=ID or ?incident=ID: the event and the patterns for it.
pub async fn suggest(State(app): State<App>, headers: HeaderMap, Query(q): Query<SuggestQuery>) -> Api {
    admin(&app, &headers)?;
    let found = {
        let db = app.db.lock().unwrap();
        find(&db, &q).map_err(internal)?
    };
    let (from, s) = found.ok_or_else(|| (StatusCode::NOT_FOUND, crate::i18n::en("err_not_found")))?;
    // The new rule is for this source, unless it has been deleted since.
    let source = {
        let db = app.db.lock().unwrap();
        store::integrations(&db).map_err(internal)?.into_iter().find(|i| i.id == s.source).map(|i| i.id)
    };
    let choices = choices(&s.host, &s.service, &s.title, &s.key);
    if choices.is_empty() {
        return Err(bad("err_rule_from_nothing"));
    }
    // A rule that takes this alert already: another one at the end of the list would never apply.
    let rules = Monitoring::current(&app);
    let from_source = s.source.clone();
    let mut answer = json!({
        "from": from, "host": s.host, "service": s.service, "title": s.title, "key": s.key,
        "severity": s.severity, "integration_name": s.integration_name, "source": source.unwrap_or_default(), "choices": choices,
    });
    answer["covered"] = json!(hooks::find_rule_at(&rules, &from_source, &s.event())
        .map(|(at, _)| json!({"id": rules[at].id, "position": at + 1, "rule": Monitoring::label(&rules[at])})));
    Ok(Json(answer))
}

/// The event behind the query: the log entry, or for a message the newest log entry that made
/// it, else the message itself (when the log was off or the entry is gone).
fn find(db: &Connection, q: &SuggestQuery) -> rusqlite::Result<Option<(&'static str, Seen)>> {
    if let Some(id) = q.inbound {
        let sql =
            format!("SELECT {SEEN_COLS} FROM inbound_log WHERE id=?1 AND result NOT IN ('rejected','unrecognized')");
        return Ok(seen(db, &sql, &id)?.map(|s| ("inbound", s)));
    }
    let Some(id) = q.incident.as_deref().filter(|i| !i.is_empty()) else { return Ok(None) };
    let sql = format!("SELECT {SEEN_COLS} FROM inbound_log WHERE incident=?1 ORDER BY seq DESC LIMIT 1");
    if let Some(s) = seen(db, &sql, &id)? {
        return Ok(Some(("inbound", s)));
    }
    let Some(i) = store::incident(db, id)? else { return Ok(None) };
    // Only messages of monitoring integrations: not the silent alarm, the hub or a hand-written one.
    if i.ext_key.is_none() || ["alarm", "hub", "manual"].contains(&i.source.as_str()) {
        return Ok(None);
    }
    let name = db
        .query_row("SELECT name FROM integrations WHERE id=?1", [&i.source], |r| r.get(0))
        .optional()?
        .unwrap_or_default();
    Ok(Some((
        "incident",
        Seen {
            key: i.ext_key.unwrap_or_default(),
            title: i.title,
            severity: i.severity,
            host: String::new(),
            service: String::new(),
            integration_name: name,
            source: i.source,
        },
    )))
}

/// The alert behind a message of an integration.
pub fn event_of(db: &Connection, incident: &str) -> rusqlite::Result<Option<Event>> {
    let q = SuggestQuery { inbound: None, incident: Some(incident.to_string()) };
    Ok(find(db, &q)?.map(|(_, s)| s.event()))
}

#[derive(Deserialize)]
pub struct TrialForm {
    pattern: String,
    /// The rule being changed; without it, the new rule goes to the end of the list.
    #[serde(default)]
    id: String,
    /// The integration the rule is for: only its events count. Empty: all.
    #[serde(default)]
    source: String,
}

/// POST /api/admin/rules/trial {pattern, id?, source?}: how many of the latest events the rule would have
/// fitted, and how many of them a rule further up takes first. Nothing is saved or sent.
pub async fn try_pattern(State(app): State<App>, headers: HeaderMap, Json(form): Json<TrialForm>) -> Api {
    admin(&app, &headers)?;
    let pattern = form.pattern.trim();
    if pattern.is_empty() || pattern.chars().count() > PATTERN_MAX {
        return Err(bad("err_rule"));
    }
    let rules = Monitoring::current(&app);
    let position = rules.iter().position(|r| r.id == form.id && !form.id.is_empty()).unwrap_or(rules.len());
    let events = {
        let db = app.db.lock().unwrap();
        recent_events(&db, &form.source, TRIAL_EVENTS).map_err(internal)?
    };
    let days = app.settings.read().unwrap().inbound_log_days;
    let t = trial(&rules, position, pattern, &events);
    let mut answer = serde_json::to_value(t).map_err(internal)?;
    answer["days"] = json!(days);
    Ok(Json(answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(host: &str, service: &str, title: &str) -> Event {
        Event {
            key: format!("{host}:{service}"),
            problem: true,
            title: title.into(),
            message: String::new(),
            severity: "error".into(),
            host: host.into(),
            service: service.into(),
        }
    }

    fn rule(pattern: &str) -> Rule {
        Rule { id: pattern.into(), pattern: pattern.into(), title: "t".into(), ..Default::default() }
    }

    #[test]
    fn four_ways_for_host_service_and_title() {
        let c = choices("mail01", "SMTP", "SMTP down", "k1");
        let got: Vec<_> = c.iter().map(|c| (c.kind, c.pattern.as_str())).collect();
        assert_eq!(
            got,
            [("exact", "mail01/SMTP"), ("host", "mail01/*"), ("service", "*/SMTP"), ("title", "SMTP down")]
        );
        // Each one fits the event it was made from.
        let e = event("mail01", "SMTP", "SMTP down");
        for c in &c {
            assert!(hooks::find_rule_at(&[rule(&c.pattern)], "", &e).is_some(), "{}", c.pattern);
        }
    }

    #[test]
    fn host_only_service_only_and_title_only() {
        let kinds = |c: Vec<Choice>| c.into_iter().map(|c| (c.kind, c.pattern)).collect::<Vec<_>>();
        assert_eq!(
            kinds(choices("web01", "", "Ping lost", "")),
            [("host", "web01/*".to_string()), ("title", "Ping lost".to_string())]
        );
        // Without a title, the key does not stand in once host or service give a choice.
        assert_eq!(kinds(choices("web01", "", "", "k1")), [("host", "web01/*".to_string())]);
        assert_eq!(kinds(choices("", "Backup", "", "")), [("service", "*/Backup".to_string())]);
        assert_eq!(kinds(choices("", "", "Certificate expires", "k")), [("title", "Certificate expires".to_string())]);
        assert_eq!(kinds(choices(" ", "", "", "azure:123")), [("title", "azure:123".to_string())]);
        assert!(choices("", "", "", "").is_empty());
    }

    #[test]
    fn long_names_are_cut_and_still_fit() {
        let host = "h".repeat(300);
        let c = choices(&host, "", "", "");
        assert_eq!(c[0].pattern.chars().count(), PATTERN_MAX);
        assert!(hooks::find_rule_at(&[rule(&c[0].pattern)], "", &event(&host, "x", "")).is_some());
        // Line breaks do not end up in a pattern.
        assert_eq!(choices("a\nb", "", "", "")[0].pattern, "a b/*");
    }

    #[test]
    fn trial_counts_fitting_events_and_those_taken_further_up() {
        let events = [
            event("mail01", "SMTP", "down"),
            event("mail02", "SMTP", "down"),
            event("mail01", "IMAP", "down"),
            event("web01", "HTTP", "down"),
        ];
        let events = events.map(|e| (if e.host == "mail02" { "b" } else { "a" }.to_string(), e));
        let rules = [rule("mail02/*"), rule("web*/*")];
        // New rule at the end: mail02/SMTP is taken by rule 1 first.
        let t = trial(&rules, rules.len(), "*/SMTP", &events);
        assert_eq!(t, Trial { checked: 4, matched: 2, earlier: 1, position: 3 });
        // Changing rule 1 itself: nothing is above it.
        let t = trial(&rules, 0, "*/SMTP", &events);
        assert_eq!(t, Trial { checked: 4, matched: 2, earlier: 0, position: 1 });
        // A rule further up for another source takes nothing of source b.
        let other = [Rule { source: "a".into(), ..rule("mail02/*") }];
        assert_eq!(trial(&other, 1, "*/SMTP", &events).earlier, 0);
        // The key and the title count as in the real thing.
        assert_eq!(trial(&[], 0, "down", &events).matched, 4);
        assert_eq!(trial(&[], 0, "mail01:*", &events).matched, 2);
        assert_eq!(trial(&rules, 2, "x", &[]), Trial { checked: 0, matched: 0, earlier: 0, position: 3 });
    }
}
