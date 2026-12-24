//! Monitoring sources as a file, and a new address for one of them. The file never holds an address
//! or its hash: whoever has the address can send alerts. An import makes a new one for every new source.

use crate::store::{self, now, Integration};
use crate::{actor, admin, bad, check_targets, clean, i18n, internal, rulesets, sha256_hex, Api, App, HttpError};
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tracing::info;

pub const FORMAT: &str = "notiflag-sources";
pub const VERSION: u64 = 1;
/// More than this in one file is a mistake.
const MAX: usize = 500;

/// A source as the file has it.
#[derive(Serialize, Clone, Debug, PartialEq)]
struct Entry {
    name: String,
    unmatched: String,
    delay_seconds: i64,
    /// Empty: everyone.
    targets: Vec<String>,
}

impl From<&Integration> for Entry {
    fn from(i: &Integration) -> Self {
        Entry {
            name: i.name.clone(),
            unmatched: i.unmatched.clone(),
            delay_seconds: i.delay_seconds,
            targets: i.targets.clone(),
        }
    }
}

/// The address is shown once; only its SHA-256 is stored.
pub fn new_token() -> String {
    format!("sb_{}", crate::random_token())
}

/// GET /api/admin/integrations/export
pub async fn export(State(app): State<App>, headers: HeaderMap) -> Result<Response, HttpError> {
    admin(&app, &headers)?;
    let all = store::integrations(&app.db.lock().unwrap()).map_err(internal)?;
    let file = json!({
        "format": FORMAT, "version": VERSION, "exported_at": rulesets::timestamp(),
        "sources": all.iter().map(Entry::from).collect::<Vec<_>>(),
    });
    let text = serde_json::to_string_pretty(&file).map_err(internal)?;
    let name = format!("attachment; filename=\"{FORMAT}-{}.json\"", &rulesets::timestamp()[..10]);
    Ok(([(header::CONTENT_TYPE, "application/json".to_string()), (header::CONTENT_DISPOSITION, name)], text)
        .into_response())
}

/// POST /api/admin/integrations/{id}/token: a new address; the old one is refused from now on.
pub async fn renew(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    let by = actor(&app, &headers)?;
    let token = new_token();
    let n = store::set_token(&app.db.lock().unwrap(), &id, &sha256_hex(&token)).map_err(internal)?;
    if n == 0 {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_not_found")));
    }
    info!(by = %by, integration = %id, "new address for a source");
    Ok(Json(json!({"token": token})))
}

#[derive(Deserialize)]
pub struct ImportForm {
    file: Value,
    /// What happens to a source that is there already (same name): `skip` (standard) or `update`.
    #[serde(default)]
    existing: String,
    /// Without it nothing is stored: the answer is the preview.
    #[serde(default)]
    apply: bool,
    /// From the preview: refused when the sources have changed since.
    #[serde(default)]
    base: String,
}

#[derive(Serialize, Debug, PartialEq)]
struct Problem {
    /// Place in the file, from 0; null: the file as a whole.
    index: Option<usize>,
    source: String,
    error: String,
}

#[derive(Default, Debug)]
struct Plan {
    new: Vec<Entry>,
    /// The source as it is, and as it will be.
    changed: Vec<(Integration, Entry)>,
    unchanged: usize,
    skipped: Vec<String>,
    problems: Vec<Problem>,
}

fn sources_of(file: &Value) -> Result<&Vec<Value>, &'static str> {
    if file["format"].as_str() != Some(FORMAT) {
        return Err("err_sources_format");
    }
    if file["version"].as_u64().is_none_or(|v| v > VERSION) {
        return Err("err_import_version");
    }
    let list = file["sources"].as_array().ok_or("err_sources_format")?;
    if list.len() > MAX {
        return Err("err_sources_max");
    }
    Ok(list)
}

/// One source of the file, for a new one (`old` is None) or over the one that is there. What the
/// file does not name stays; a new source has to name its recipients, because none means everyone.
fn read(
    given: &Value,
    name: &str,
    old: Option<&Integration>,
    check: &dyn Fn(&str) -> Result<String, String>,
) -> Result<Entry, String> {
    let wrong = || i18n::en("err_integration");
    let mut e = old.map(Entry::from).unwrap_or(Entry {
        name: String::new(),
        unmatched: "draft".into(),
        delay_seconds: 0,
        targets: Vec::new(),
    });
    e.name = name.to_string();
    match given.get("unmatched") {
        None => {}
        Some(v) => match v.as_str() {
            Some(u) if ["draft", "publish", "ignore"].contains(&u) => e.unmatched = u.to_string(),
            _ => return Err(wrong()),
        },
    }
    if let Some(v) = given.get("delay_seconds") {
        e.delay_seconds = v.as_i64().ok_or_else(wrong)?.clamp(0, 3600);
    }
    match given.get("targets") {
        None if old.is_some() => {}
        None => return Err(i18n::en("err_sources_targets")),
        Some(v) => {
            let list = v.as_array().ok_or_else(|| i18n::en("err_sources_targets"))?;
            e.targets = list
                .iter()
                .map(|t| check(t.as_str().ok_or_else(|| i18n::en("err_target_format"))?))
                .collect::<Result<_, _>>()?;
        }
    }
    Ok(e)
}

fn plan(list: &[Value], current: &[Integration], update: bool, check: &dyn Fn(&str) -> Result<String, String>) -> Plan {
    let mut p = Plan::default();
    let mut seen = std::collections::HashSet::new();
    for (index, given) in list.iter().enumerate() {
        let name = clean(given["name"].as_str().unwrap_or(""), 60);
        let mut problem = |error: String| p.problems.push(Problem { index: Some(index), source: name.clone(), error });
        if name.is_empty() {
            problem(i18n::en("err_integration"));
            continue;
        }
        let lower = name.to_lowercase();
        if !seen.insert(lower.clone()) {
            problem(i18n::en("err_sources_twice"));
            continue;
        }
        let same: Vec<_> = current.iter().filter(|i| i.name.to_lowercase() == lower).collect();
        if !same.is_empty() && !update {
            p.skipped.push(name);
            continue;
        }
        if same.len() > 1 {
            problem(i18n::en("err_sources_twice"));
            continue;
        }
        match (read(given, &name, same.first().copied(), check), same.first()) {
            (Err(error), _) => problem(error),
            (Ok(e), None) => p.new.push(e),
            (Ok(e), Some(old)) if Entry::from(*old) == e => p.unchanged += 1,
            (Ok(e), Some(old)) => p.changed.push(((*old).clone(), e)),
        }
    }
    p
}

/// The fields that differ, for the preview.
fn fields(old: &Entry, new: &Entry) -> Vec<Value> {
    let (old, new) = (json!(old), json!(new));
    ["name", "unmatched", "delay_seconds", "targets"]
        .into_iter()
        .filter(|f| old[f] != new[f])
        .map(|f| json!({"field": f, "old": old[f], "new": new[f]}))
        .collect()
}

/// POST /api/admin/integrations/import {file, existing?, apply?, base?}
pub async fn import(State(app): State<App>, headers: HeaderMap, Json(form): Json<ImportForm>) -> Api {
    let by = actor(&app, &headers)?;
    let update = match form.existing.as_str() {
        "" | "skip" => false,
        "update" => true,
        _ => return Err(bad("err_import_mode")),
    };
    let check = |t: &str| match check_targets(&app, &[t.to_string()]) {
        Ok(mut one) => Ok(one.pop().unwrap_or_default()),
        Err((_, text)) => Err(format!("{text}: {t}")),
    };
    // Held from here on: what the preview is compared with is what gets changed.
    let db = app.db.lock().unwrap();
    let current = store::integrations(&db).map_err(internal)?;
    let base = rulesets::fingerprint(&current.iter().map(|i| (&i.id, Entry::from(i))).collect::<Vec<_>>());
    if form.apply && !form.base.is_empty() && form.base != base {
        return Err((StatusCode::CONFLICT, i18n::en("err_sources_stale")));
    }
    let list = sources_of(&form.file);
    let total = list.as_ref().map_or(0, |l| l.len());
    let p = match list {
        Ok(list) => plan(list, &current, update, &check),
        Err(key) => Plan {
            problems: vec![Problem { index: None, source: String::new(), error: i18n::en(key) }],
            ..Plan::default()
        },
    };
    let applied = form.apply && p.problems.is_empty();
    let changes: Vec<Value> = p
        .changed
        .iter()
        .map(|(old, new)| json!({"name": old.name, "fields": fields(&Entry::from(old), new)}))
        .collect();
    let mut created = Vec::new();
    if applied {
        let with = |e: &Entry, i: Integration| Integration {
            name: e.name.clone(),
            unmatched: e.unmatched.clone(),
            delay_seconds: e.delay_seconds,
            targets: e.targets.clone(),
            ..i
        };
        let fresh = || Integration {
            id: uuid::Uuid::new_v4().to_string(),
            name: String::new(),
            unmatched: String::new(),
            delay_seconds: 0,
            targets: Vec::new(),
            created_at: now(),
            last_seen: None,
            events: 0,
        };
        let new: Vec<(Integration, String)> = p.new.iter().map(|e| (with(e, fresh()), new_token())).collect();
        let changed: Vec<Integration> = p.changed.iter().map(|(old, e)| with(e, old.clone())).collect();
        let hashed: Vec<(&Integration, String)> = new.iter().map(|(i, token)| (i, sha256_hex(token))).collect();
        store::import_integrations(&db, &hashed, &changed).map_err(internal)?;
        created = new.iter().map(|(i, token)| json!({"id": i.id, "name": i.name, "token": token})).collect();
        info!(by = %by, new = new.len(), changed = changed.len(), "sources imported");
    }
    Ok(Json(json!({
        "applied": applied, "total": total, "new": p.new, "changed": changes, "unchanged": p.unchanged,
        "skipped": p.skipped, "problems": p.problems, "created": created, "base": base,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there(id: &str, name: &str) -> Integration {
        Integration {
            id: id.into(),
            name: name.into(),
            unmatched: "publish".into(),
            delay_seconds: 60,
            targets: vec!["team:Desk".into()],
            created_at: 1,
            last_seen: Some(5),
            events: 3,
        }
    }
    fn check(t: &str) -> Result<String, String> {
        if t == "team:Gone" {
            Err(format!("unknown: {t}"))
        } else {
            Ok(t.to_string())
        }
    }
    fn list(v: Value) -> Vec<Value> {
        v.as_array().unwrap().clone()
    }

    #[test]
    fn the_file_holds_the_settings_and_nothing_secret() {
        let text = serde_json::to_string(&Entry::from(&there("a", "Zabbix"))).unwrap();
        assert_eq!(text, r#"{"name":"Zabbix","unmatched":"publish","delay_seconds":60,"targets":["team:Desk"]}"#);
    }

    #[test]
    fn same_names_are_skipped_or_updated_and_what_is_not_named_stays() {
        let current = [there("a", "Zabbix"), there("b", "PRTG")];
        let file = list(json!([
            {"name": "zabbix", "delay_seconds": 10}, {"name": "PRTG"},
            {"name": "New", "unmatched": "ignore", "targets": []},
        ]));
        let p = plan(&file, &current, false, &check);
        assert_eq!((p.skipped.len(), p.new.len(), p.changed.len(), p.problems.len()), (2, 1, 0, 0));
        let p = plan(&file, &current, true, &check);
        assert_eq!((p.skipped.len(), p.new.len(), p.changed.len(), p.unchanged), (0, 1, 1, 1));
        let (old, new) = &p.changed[0];
        assert_eq!((old.id.as_str(), new.delay_seconds, &new.targets), ("a", 10, &old.targets));
    }

    #[test]
    fn nothing_widens_to_everyone_by_accident() {
        let current = [there("a", "Zabbix")];
        let bad = |v: Value| plan(&list(json!([v])), &current, true, &check).problems.len();
        assert_eq!(bad(json!({"name": "New"})), 1, "a new source has to say who");
        assert_eq!(bad(json!({"name": "New", "targets": "all"})), 1);
        assert_eq!(bad(json!({"name": "New", "targets": ["team:Gone"]})), 1);
        assert_eq!(bad(json!({"name": "Zabbix", "targets": ["team:Desk", "team:Gone"]})), 1);
        assert_eq!(bad(json!({"name": "Zabbix", "targets": null})), 1);
        assert_eq!(bad(json!({"name": "Zabbix"})), 0);
    }

    #[test]
    fn unclear_or_wrong_entries_are_problems() {
        let twice = [there("a", "Zabbix"), there("b", "zabbix")];
        assert_eq!(plan(&list(json!([{"name": "Zabbix"}])), &twice, true, &check).problems.len(), 1);
        assert_eq!(plan(&list(json!([{"name": "Zabbix"}])), &twice, false, &check).problems.len(), 0);
        let file = list(json!([{"name": "A", "targets": []}, {"name": "a", "targets": []}, {}, 7,
            {"name": "B", "targets": [], "unmatched": "x"}]));
        assert_eq!(plan(&file, &[], false, &check).problems.len(), 4);
        assert!(sources_of(&json!({"format": "notiflag-monitoring-rules", "version": 1, "sources": []})).is_err());
        assert_eq!(
            sources_of(&json!({"format": FORMAT, "version": 2, "sources": []})).unwrap_err(),
            "err_import_version"
        );
        assert!(sources_of(&json!({"format": FORMAT, "version": 1, "sources": []})).is_ok());
    }
}
