//! "Which rule applies?" for monitoring: an event typed in or taken from the inbound log, run
//! through the same evaluation as a real alert ([`hooks::decide`]), without storing or sending
//! anything.

use crate::hooks::{self, Action, Event};
use crate::rulesets::{Kind, Monitoring};
use crate::store::{self, Integration};
use crate::{admin, bad, internal, Api, App};
use axum::{extract::State, http::HeaderMap, Json};
use rusqlite::{Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ProbeForm {
    /// The integration that would receive the event (its setting for alerts without a rule, its
    /// waiting time and default recipients count).
    integration: String,
    /// An entry of the inbound log to take the event from, instead of the fields below.
    inbound: Option<i64>,
    host: String,
    service: String,
    title: String,
    message: String,
    severity: String,
}

/// The event as the generic format reads it: the fields of the form are a webhook body.
pub fn typed_event(host: &str, service: &str, title: &str, message: &str, severity: &str) -> Option<Event> {
    let body = json!({"status": "problem", "host": host.trim(), "service": service.trim(), "title": title.trim(),
                      "message": message.trim(), "severity": severity.trim()});
    hooks::parse(&body).into_iter().next()
}

/// The event behind an inbound log entry, and the integration it came from. The stored data is
/// read again the way it was then; when it cannot be (cut short, or not understood), the columns
/// of the entry stand in.
fn logged_event(db: &Connection, id: i64) -> rusqlite::Result<Option<(Event, String)>> {
    let row = db
        .query_row(
            "SELECT key, title, severity, host, service, integration, payload FROM inbound_log
             WHERE id=?1 AND problem IS NOT NULL",
            [id],
            |r| {
                Ok((
                    Event {
                        key: r.get(0)?,
                        problem: true,
                        title: r.get(1)?,
                        message: String::new(),
                        severity: r.get(2)?,
                        host: r.get(3)?,
                        service: r.get(4)?,
                    },
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((columns, integration, payload)) = row else { return Ok(None) };
    let parsed = serde_json::from_str::<Value>(&payload).ok().map(|v| hooks::parse(&v)).unwrap_or_default();
    let event = parsed.into_iter().find(|e| e.key == columns.key).unwrap_or(columns);
    // Tried as the problem it was or would be: a recovery decides nothing about rules.
    Ok(Some((Event { problem: true, ..event }, integration)))
}

/// POST /api/admin/rules/check: which rule an event would meet, who would get it and how the bar
/// would read. Nothing is stored or sent.
pub async fn check(State(app): State<App>, headers: HeaderMap, Json(form): Json<ProbeForm>) -> Api {
    admin(&app, &headers)?;
    let (event, integration, open) = {
        let db = app.db.lock().unwrap();
        let (event, from) = match form.inbound {
            Some(id) => logged_event(&db, id).map_err(internal)?.ok_or_else(|| bad("err_check_event"))?,
            None => (
                typed_event(&form.host, &form.service, &form.title, &form.message, &form.severity)
                    .ok_or_else(|| bad("err_check_event"))?,
                String::new(),
            ),
        };
        // The integration chosen in the form; for a logged event without one, the one it came from.
        let id = if form.integration.is_empty() { from } else { form.integration.clone() };
        let integration = store::integrations(&db)
            .map_err(internal)?
            .into_iter()
            .find(|i| i.id == id)
            .ok_or_else(|| bad("err_check_integration"))?;
        let open = store::open_by_key(&db, &integration.id, &event.key).map_err(internal)?.is_some();
        (event, integration, open)
    };
    let rules = Monitoring::current(&app);
    let (decision, action) = hooks::decide(&integration, &rules, &event, None, store::now());
    Ok(Json(answer(&event, &integration, &decision, &action, open)))
}

fn answer(e: &Event, integration: &Integration, d: &hooks::Decision, action: &Action, open: bool) -> Value {
    let rule = d.path.iter().find(|s| s["step"] == "rule").cloned();
    let message = match action {
        Action::Insert(i) => json!({
            "title": i.title, "message": i.message, "severity": i.severity, "targets": i.targets,
            "status": i.status, "delay_seconds": i.starts_at - i.created_at,
        }),
        _ => Value::Null,
    };
    json!({
        "event": {"key": e.key, "host": e.host, "service": e.service, "title": e.title,
                  "message": e.message, "severity": e.severity},
        "integration": {"id": integration.id, "name": integration.name, "unmatched": integration.unmatched},
        "result": d.result,
        "rule": rule,
        "path": d.path,
        "incident": message,
        // A real alert with this key now would only count as a repeat of the open message.
        "open": open,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Rule;

    fn integration(unmatched: &str, delay: i64) -> Integration {
        Integration {
            id: "i1".into(),
            name: "Zabbix".into(),
            unmatched: unmatched.into(),
            delay_seconds: delay,
            targets: vec!["team:EDV".into()],
            created_at: 0,
            last_seen: None,
            events: 0,
        }
    }

    fn rule(pattern: &str, title: &str, message: &str, severity: &str, targets: &[&str]) -> Rule {
        Rule {
            id: pattern.into(),
            pattern: pattern.into(),
            title: title.into(),
            message: message.into(),
            severity: severity.into(),
            targets: targets.iter().map(|t| t.to_string()).collect(),
            tags: vec![],
            ..Default::default()
        }
    }

    #[test]
    fn typed_fields_read_like_a_generic_webhook() {
        let e = typed_event(" mail01 ", "SMTP", "", "port 25", "warning").unwrap();
        assert_eq!(
            (e.key.as_str(), e.title.as_str(), e.severity.as_str()),
            ("mail01/SMTP", "SMTP (mail01)", "warning")
        );
        assert!(e.problem);
        assert!(typed_event("", "", "", "nur Text", "").is_none());
    }

    #[test]
    fn the_first_fitting_rule_with_placeholders_filled() {
        let rules = [
            rule("db*/*", "DB", "", "", &[]),
            rule("*/SMTP", "E-Mail auf {host} gestört", "{message}", "error", &["team:Empfang"]),
            rule("mail*/*", "nie", "", "", &[]),
        ];
        let e = typed_event("mail01", "SMTP", "", "port 25 closed", "warning").unwrap();
        let (d, a) = hooks::decide(&integration("draft", 120), &rules, &e, None, 1000);
        let v = answer(&e, &integration("draft", 120), &d, &a, false);
        assert_eq!(v["result"], "rule");
        assert_eq!((v["rule"]["position"].clone(), v["rule"]["pattern"].clone()), (json!(2), json!("*/SMTP")));
        assert_eq!(
            v["incident"],
            json!({"title": "E-Mail auf mail01 gestört", "message": "port 25 closed", "severity": "error",
                   "targets": ["team:Empfang"], "status": "active", "delay_seconds": 120})
        );
    }

    #[test]
    fn without_a_rule_the_setting_of_the_integration_decides() {
        let e = typed_event("nas1", "RAID", "RAID degraded", "", "").unwrap();
        for (unmatched, result, status) in
            [("draft", "draft", Some("draft")), ("publish", "published", Some("active")), ("ignore", "dropped", None)]
        {
            let (d, a) = hooks::decide(&integration(unmatched, 0), &[], &e, None, 1000);
            let v = answer(&e, &integration(unmatched, 0), &d, &a, false);
            assert_eq!(v["result"], result, "{unmatched}");
            assert_eq!(v["incident"]["status"].as_str(), status, "{unmatched}");
            if status.is_some() {
                assert_eq!(v["incident"]["targets"], json!(["team:EDV"]));
                assert_eq!(v["incident"]["title"], "RAID degraded");
            }
            assert!(v["rule"].is_null());
        }
    }
}
