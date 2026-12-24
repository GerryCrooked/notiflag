//! Changing a message that is on screen or planned: its text, severity and times, never who it is for.
//! It keeps its id, so a desktop takes over the new text without an all-clear and without a sound.

use crate::store::{self, now, Incident};
use crate::{actor, alarm, bad, check_severity, clean, i18n, internal, uplink, Api, App, HttpError};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Deserializer};
use serde_json::json;

/// A field that is there, even if it is null: null takes a time away, a missing field leaves it.
fn given<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<i64>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// What is left out stays as it is.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Change {
    title: Option<String>,
    message: Option<String>,
    severity: Option<String>,
    /// Only while the message is planned; null: now.
    #[serde(deserialize_with = "given")]
    starts_at: Option<Option<i64>>,
    /// null: no end.
    #[serde(deserialize_with = "given")]
    ends_at: Option<Option<i64>>,
    /// Refused unless they are the ones the message has.
    targets: Option<Vec<String>>,
    /// The version this change is based on, see `store::Changed`. Without it the last change wins.
    version: Option<i64>,
}

/// The message as it will be. `shared`: other servers have it already.
fn changed(i: &Incident, c: Change, shared: bool, t: i64) -> Result<Incident, HttpError> {
    if i.status != "active" || i.ends_at.is_some_and(|end| end <= t) {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_change_over")));
    }
    if i.source == alarm::SOURCE || i.source == uplink::SOURCE {
        return Err(bad("err_change_source"));
    }
    if c.targets.is_some_and(|targets| targets != i.targets) {
        return Err(bad("err_change_recipients"));
    }
    let begun = i.starts_at <= t;
    // An add-on has handed it on, and what it handed on does not change with it.
    if begun && shared {
        return Err(bad("err_change_shared"));
    }
    let mut next = i.clone();
    if let Some(title) = c.title {
        next.title = clean(&title, 120);
        if next.title.is_empty() {
            return Err(bad("err_title"));
        }
    }
    if let Some(message) = c.message {
        next.message = clean(&message, 1500);
    }
    if let Some(severity) = c.severity {
        next.severity = check_severity(Some(&severity))?;
    }
    match c.starts_at {
        Some(at) if begun && at != Some(i.starts_at) => return Err(bad("err_change_begun")),
        Some(at) if !begun => next.starts_at = at.filter(|at| *at > t).unwrap_or(t),
        _ => {}
    }
    if let Some(end) = c.ends_at {
        next.ends_at = end;
    }
    if next.ends_at.is_some_and(|end| end <= next.starts_at.max(t)) {
        return Err(bad("err_end_before_start"));
    }
    Ok(next)
}

/// PUT /api/admin/incidents/{id}
pub async fn change(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(form): Json<Change>,
) -> Api {
    let by = actor(&app, &headers)?;
    let answer = {
        let db = app.db.lock().unwrap();
        let before = store::incident(&db, &id).map_err(internal)?;
        let before = before.ok_or_else(|| (StatusCode::NOT_FOUND, i18n::en("err_change_over")))?;
        let version = store::changed(&db, &id).map_err(internal)?.version;
        let kind = |t: &String| t.split_once(':').map(|(kind, _)| kind.to_string()).unwrap_or_default();
        let foreign = |t: &String| app.ext.as_ref().is_some_and(|e| e.target_kinds.contains(&kind(t).as_str()));
        let based_on = form.version;
        let next = changed(&before, form, before.targets.iter().any(foreign), now())?;
        if based_on.is_some_and(|v| v != version) {
            return Err((StatusCode::CONFLICT, i18n::en("err_change_conflict")));
        }
        if next != before {
            store::change_incident(&db, &next, &by).map_err(internal)?;
        }
        let mut answer = json!(next);
        store::changed(&db, &id).map_err(internal)?.add_to(&mut answer);
        answer
    };
    crate::refresh(&app);
    app.uplink_wake.notify_one();
    Ok(Json(answer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks;
    use serde_json::Value;

    const T: i64 = 1_000_000;

    fn message(starts_at: i64, ends_at: Option<i64>) -> Incident {
        Incident {
            id: "m".into(),
            title: "Old".into(),
            message: "text".into(),
            severity: "error".into(),
            targets: vec!["team:Desk".into()],
            status: "active".into(),
            source: "manual".into(),
            ext_key: None,
            created_at: T - 100,
            starts_at,
            ends_at,
            resolved_at: None,
            created_by: "anna".into(),
            approved_by: None,
            resolved_by: None,
            alarm: None,
        }
    }
    fn form(v: Value) -> Change {
        serde_json::from_value(v).unwrap()
    }
    /// The text of the refusal, or the message.
    fn try_it(i: &Incident, v: Value) -> Result<Incident, String> {
        changed(i, form(v), false, T).map_err(|e| e.1)
    }

    #[test]
    fn only_what_is_given_changes() {
        let i = message(T - 10, Some(T + 60));
        assert_eq!(try_it(&i, json!({})).unwrap(), i);
        let next = try_it(&i, json!({"title": " New ", "severity": "info"})).unwrap();
        assert_eq!(next, Incident { title: "New".into(), severity: "info".into(), ..i.clone() });
        assert_eq!(try_it(&i, json!({"ends_at": null})).unwrap().ends_at, None, "null takes the end away");
        assert_eq!(try_it(&i, json!({"message": ""})).unwrap().message, "");
        assert_eq!(try_it(&i, json!({"ends_at": T})), Err(i18n::en("err_end_before_start")));
        assert_eq!(try_it(&i, json!({"title": "  "})), Err(i18n::en("err_title")));
        assert_eq!(try_it(&i, json!({"severity": "alarm"})), Err(i18n::en("err_severity")));
    }

    #[test]
    fn recipients_never_change() {
        let i = message(T - 10, None);
        for targets in [json!([]), json!(["team:Other"])] {
            assert_eq!(try_it(&i, json!({"targets": targets})), Err(i18n::en("err_change_recipients")));
        }
        assert_eq!(try_it(&i, json!({"targets": ["team:Desk"], "title": "New"})).unwrap().targets, i.targets);
    }

    #[test]
    fn the_start_moves_only_while_planned() {
        let begun = message(T, None);
        assert_eq!(try_it(&begun, json!({"starts_at": T + 60})), Err(i18n::en("err_change_begun")));
        assert_eq!(try_it(&begun, json!({"starts_at": null})), Err(i18n::en("err_change_begun")));
        assert_eq!(try_it(&begun, json!({"starts_at": T})).unwrap(), begun);
        let planned = message(T + 60, Some(T + 120));
        assert_eq!(try_it(&planned, json!({"starts_at": T + 90})).unwrap().starts_at, T + 90);
        assert_eq!(try_it(&planned, json!({"starts_at": null})).unwrap().starts_at, T, "now");
        assert_eq!(try_it(&planned, json!({"starts_at": T + 120})), Err(i18n::en("err_end_before_start")));
    }

    #[test]
    fn alarms_the_providers_messages_and_what_is_over_stay() {
        let i = message(T - 10, None);
        for source in [alarm::SOURCE, uplink::SOURCE] {
            let i = Incident { source: source.into(), ..i.clone() };
            assert_eq!(try_it(&i, json!({"title": "New"})), Err(i18n::en("err_change_source")));
        }
        for status in ["resolved", "draft", "discarded"] {
            let i = Incident { status: status.into(), ..i.clone() };
            assert_eq!(try_it(&i, json!({"title": "New"})), Err(i18n::en("err_change_over")));
        }
        assert!(try_it(&message(T - 10, Some(T)), json!({"ends_at": null})).is_err(), "ended this moment");
        // Handed on by an add-on: only as long as it has not begun.
        let shared = |i: &Incident| changed(i, form(json!({"title": "New"})), true, T).is_ok();
        assert!(!shared(&i) && shared(&message(T + 60, None)));
    }

    /// A monitoring system goes on reporting: the changed text stays, and its all-clear ends the message.
    #[test]
    fn monitoring_keeps_the_text_and_ends_the_message() {
        let conn = store::open(":memory:").unwrap();
        let integration = store::Integration {
            id: "zabbix".into(),
            name: "Zabbix".into(),
            unmatched: "publish".into(),
            delay_seconds: 0,
            targets: vec![],
            created_at: 0,
            last_seen: None,
            events: 0,
        };
        let event =
            |status: &str| hooks::parse(&json!({"status": status, "host": "mail", "service": "SMTP"})).remove(0);
        let apply = |status: &str| hooks::apply(&conn, &integration, &[], &event(status)).unwrap();
        let id = apply("CRIT").incident.unwrap();
        let before = store::incident(&conn, &id).unwrap().unwrap();
        let next = changed(&before, form(json!({"title": "Mail is back at 3 pm"})), false, now()).unwrap();
        assert_eq!(store::change_incident(&conn, &next, "anna").unwrap(), 1);
        assert_eq!(apply("CRIT").outcome, "duplicate");
        let live = store::live_incidents(&conn, 60).unwrap();
        assert_eq!((live.len(), live[0].id.as_str(), live[0].title.as_str()), (1, &*id, "Mail is back at 3 pm"));
        let said = store::changed(&conn, &id).unwrap();
        assert_eq!((said.version, said.by.as_str()), (1, "anna"));
        assert_eq!(apply("OK").outcome, "resolved");
        assert_eq!(store::change_incident(&conn, &next, "ben").unwrap(), 0, "it is over");
    }
}
