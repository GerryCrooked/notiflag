//! Approving a message that waits: as it came, or with other words and recipients, and on request
//! together with a rule, so that the next alert of this kind needs nobody.

use crate::hooks::{self, Event};
use crate::rulesets::{Kind, Monitoring};
use crate::store::{self, Incident, Rule};
use crate::{actor, bad, check_severity, check_targets, clean, i18n, internal, suggest, uplink, Api, App, HttpError};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use tracing::info;

/// What is left out stays as the message has it. An empty list of recipients means everyone.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Approval {
    title: Option<String>,
    message: Option<String>,
    severity: Option<String>,
    targets: Option<Vec<String>>,
    /// Also create a rule for the source of the alert.
    rule: Option<NewRule>,
}

#[derive(Deserialize)]
pub struct NewRule {
    /// Has to fit the alert, see `GET /api/admin/rules/suggest`.
    pattern: String,
}

impl Approval {
    fn changes(&self) -> bool {
        self.title.is_some() || self.message.is_some() || self.severity.is_some() || self.targets.is_some()
    }
}

/// The message as it will be sent. `targets` are checked already.
fn adapted(i: &Incident, form: &Approval, targets: Option<Vec<String>>) -> Result<Incident, HttpError> {
    let mut next = i.clone();
    if let Some(title) = &form.title {
        next.title = clean(title, 120).replace('\n', " ");
        if next.title.is_empty() {
            return Err(bad("err_title"));
        }
    }
    if let Some(message) = &form.message {
        next.message = clean(message, 1500);
    }
    if let Some(severity) = &form.severity {
        next.severity = check_severity(Some(severity))?;
    }
    if let Some(targets) = targets {
        next.targets = targets;
    }
    Ok(next)
}

/// The rule that does from now on what is being approved. Words that were not changed come from
/// each alert: a rule for a whole host must not say about every service what this one said.
fn rule_for(pattern: &str, before: &Incident, next: &Incident, e: &Event) -> Rule {
    let one = suggest::choices(&e.host, &e.service, &e.title, &e.key)
        .iter()
        .any(|c| c.pattern == pattern && ["exact", "title"].contains(&c.kind));
    Rule {
        pattern: pattern.to_string(),
        title: if next.title == before.title && !one { "{title}".into() } else { next.title.clone() },
        message: if next.message == before.message { "{message}".into() } else { next.message.clone() },
        severity: next.severity.clone(),
        targets: next.targets.clone(),
        source: before.source.clone(),
        ..Rule::default()
    }
}

/// POST /api/admin/incidents/{id}/publish, with or without an [`Approval`]. Message and rule are
/// stored together or not at all.
pub async fn publish(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>, body: Bytes) -> Api {
    let by = actor(&app, &headers)?;
    // Before 0.14 there was nothing to say, and scripts send an empty body of any type.
    let form = if body.trim_ascii().is_empty() {
        Approval::default()
    } else {
        Json::<Approval>::from_bytes(&body).map_err(|e| (e.status(), e.body_text()))?.0
    };
    let targets = form.targets.as_ref().map(|t| check_targets(&app, t)).transpose()?;
    let mut made = None;
    {
        let db = app.db.lock().unwrap();
        let before = store::incident(&db, &id).map_err(internal)?;
        let over = |key| (StatusCode::NOT_FOUND, i18n::en(key));
        let before = before.ok_or_else(|| over("err_approve_over"))?;
        match before.status.as_str() {
            "draft" => {}
            "active" => return Err(over("err_approve_done")),
            _ => return Err(over("err_approve_over")),
        }
        // What a service provider wrote is taken or declined as it is.
        if before.source == uplink::SOURCE && (form.changes() || form.rule.is_some()) {
            return Err(bad("err_change_source"));
        }
        let next = adapted(&before, &form, targets)?;
        let rules = match &form.rule {
            Some(new) => Some(with_rule(&app, &db, &new.pattern, &before, &next)?),
            None => None,
        };
        if store::approve(&db, &next, &by, rules.as_ref().map(|(all, _)| &all[..])).map_err(internal)? == 0 {
            return Err(over("err_approve_over"));
        }
        if let Some((all, id)) = rules {
            made = Some(id);
            *app.monitoring_rules.write().unwrap() = std::sync::Arc::new(all);
        }
    }
    if made.is_some() {
        info!(by = %by, "message approved, rule created");
    }
    crate::refresh(&app);
    app.uplink_wake.notify_one();
    Ok(Json(match made {
        Some(id) => json!({"ok": true, "rule": id}),
        None => json!({"ok": true}),
    }))
}

/// The list with the new rule at its end, and the id of that rule.
fn with_rule(
    app: &App,
    db: &rusqlite::Connection,
    pattern: &str,
    before: &Incident,
    next: &Incident,
) -> Result<(Vec<Rule>, String), HttpError> {
    let known = store::integrations(db).map_err(internal)?.iter().any(|i| i.id == before.source);
    let event = suggest::event_of(db, &before.id).map_err(internal)?.filter(|_| known);
    let event = event.ok_or_else(|| bad("err_rule_from_nothing"))?;
    let mut rules = (*Monitoring::current(app)).clone();
    // A second rule would never apply.
    if let Some((at, _)) = hooks::find_rule_at(&rules, &before.source, &event) {
        let text = i18n::en("err_approve_covered");
        return Err((StatusCode::CONFLICT, format!("{text}: {}", Monitoring::label(&rules[at]))));
    }
    let mut rule = rule_for(pattern.trim(), before, next, &event);
    Monitoring::tidy(&mut rule)?;
    // A group that is gone would leave the rule without anyone.
    rule.targets = check_targets(app, &rule.targets)?;
    if hooks::find_rule_at(std::slice::from_ref(&rule), &before.source, &event).is_none() {
        return Err(bad("err_approve_pattern"));
    }
    rule.id = uuid::Uuid::new_v4().to_string();
    let id = rule.id.clone();
    crate::rulesets::append_monitoring(&mut rules, rule)?;
    Ok((rules, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Incident {
        Incident {
            id: "d".into(),
            title: "SMTP (mail01)".into(),
            message: "timeout".into(),
            severity: "error".into(),
            targets: vec!["team:Desk".into()],
            status: "draft".into(),
            source: "zabbix".into(),
            ext_key: Some("mail01/SMTP".into()),
            created_at: 1,
            starts_at: 1,
            ends_at: None,
            resolved_at: None,
            created_by: "monitoring:Zabbix".into(),
            approved_by: None,
            resolved_by: None,
            alarm: None,
        }
    }
    fn event(service: &str) -> Event {
        Event {
            key: format!("mail01/{service}"),
            problem: true,
            title: format!("{service} (mail01)"),
            message: "timeout".into(),
            severity: "error".into(),
            host: "mail01".into(),
            service: service.into(),
        }
    }
    fn form(v: serde_json::Value) -> Approval {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn what_is_left_out_stays_and_an_empty_list_is_everyone() {
        let i = draft();
        assert_eq!(adapted(&i, &form(json!({})), None).unwrap(), i);
        assert_eq!(adapted(&i, &form(json!({"targets": null})), None).unwrap().targets, i.targets);
        let next = adapted(&i, &form(json!({"title": " E-Mail\ndown ", "severity": "info"})), Some(vec![])).unwrap();
        assert_eq!((next.title.as_str(), next.severity.as_str(), next.targets.len()), ("E-Mail down", "info", 0));
        assert_eq!((next.message.as_str(), next.ext_key.as_deref()), ("timeout", Some("mail01/SMTP")));
        assert_eq!(adapted(&i, &form(json!({"title": " "})), None).unwrap_err().1, i18n::en("err_title"));
        assert!(adapted(&i, &form(json!({"severity": "alarm"})), None).is_err());
    }

    #[test]
    fn the_rule_says_the_new_words_and_leaves_the_others_to_each_alert() {
        let i = draft();
        let exact = rule_for("mail01/SMTP", &i, &i, &event("SMTP"));
        assert_eq!((exact.title.as_str(), exact.message.as_str()), ("SMTP (mail01)", "{message}"));
        assert_eq!((exact.source.as_str(), &exact.targets), ("zabbix", &i.targets));
        let host = rule_for("mail01/*", &i, &i, &event("SMTP"));
        assert_eq!(host.title, "{title}");
        let next = adapted(&i, &form(json!({"title": "E-Mail down", "message": ""})), None).unwrap();
        let host = rule_for("mail01/*", &i, &next, &event("SMTP"));
        assert_eq!((host.title.as_str(), host.message.as_str()), ("E-Mail down", ""));
        // The next alert of the source meets it, one of another source does not.
        assert!(hooks::find_rule_at(std::slice::from_ref(&host), "zabbix", &event("IMAP")).is_some());
        assert!(hooks::find_rule_at(&[host], "prtg", &event("IMAP")).is_none());
    }
}
