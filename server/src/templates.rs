//! Texts kept for messages written by hand. A template only fills in the form, it never sends.

use crate::store::{self, DbResult};
use crate::{admin, alarm, bad, check_severity, check_targets, clean, i18n, internal, Api, App, HttpError};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const MAX: usize = 50;
const KEY: &str = "templates";
/// Stored in the place of the list on a new server until somebody changes a template: the examples,
/// in whatever language the server has by then.
const UNTOUCHED: &str = "\"examples\"";
/// The examples (`template_<name>_name`, `_title`, `_message`) and their severity.
const EXAMPLES: [(&str, &str); 5] =
    [("mail", "error"), ("internet", "error"), ("phone", "error"), ("printer", "warning"), ("maintenance", "info")];

/// Who a template is for. An empty list of recipients means everyone in a message, so a template
/// says on its own whether that is meant.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Recipients {
    /// Still to be chosen when the message is written.
    #[default]
    Choose,
    All,
    /// Those in `targets`.
    List,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub title: String,
    pub message: String,
    pub severity: String,
    pub recipients: Recipients,
    pub targets: Vec<String>,
}

fn examples(language: &str) -> Vec<Template> {
    let text = |key: &str, part: &str| i18n::text(language, &format!("template_{key}_{part}"));
    EXAMPLES
        .iter()
        .map(|(key, severity)| Template {
            id: format!("example-{key}"),
            name: text(key, "name"),
            title: text(key, "title"),
            message: text(key, "message"),
            severity: severity.to_string(),
            ..Template::default()
        })
        .collect()
}

/// The templates written so far; None on a new server where nobody has touched the examples.
fn written(conn: &Connection) -> DbResult<Option<Vec<Template>>> {
    let Some(raw) = store::kv_get(conn, KEY)? else { return Ok(Some(Vec::new())) };
    if raw == UNTOUCHED {
        return Ok(None);
    }
    let mut all: Vec<Template> = serde_json::from_str(&raw)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))?;
    // A list without anybody in it must never turn into everyone.
    for x in all.iter_mut().filter(|x| x.recipients == Recipients::List && x.targets.is_empty()) {
        x.recipients = Recipients::Choose;
    }
    Ok(Some(all))
}

pub fn list(conn: &Connection, language: &str) -> DbResult<Vec<Template>> {
    Ok(written(conn)?.unwrap_or_else(|| examples(language)))
}

fn save(conn: &Connection, all: &[Template]) -> DbResult<()> {
    store::kv_set(conn, KEY, &json!(all).to_string())
}

/// A new server starts with the examples.
pub fn start(conn: &Connection) -> DbResult<()> {
    store::kv_set(conn, KEY, UNTOUCHED)
}

/// Recipients of all templates.
pub fn targets(conn: &Connection) -> DbResult<Vec<String>> {
    Ok(written(conn)?.unwrap_or_default().into_iter().flat_map(|x| x.targets).collect())
}

/// A template that names this notification group.
pub fn naming(conn: &Connection, team: &str) -> DbResult<Option<String>> {
    let mut all = written(conn)?.unwrap_or_default().into_iter();
    Ok(all.find(|x| x.targets.iter().any(|t| alarm::is_team(t, team))).map(|x| x.name))
}

/// Carries the new name of a notification group into the templates.
pub fn rename_team(conn: &Connection, old: &str, new: &str) -> DbResult<()> {
    let Some(mut all) = written(conn)? else { return Ok(()) };
    if alarm::rename_in(all.iter_mut().map(|x| &mut x.targets), old, new) {
        save(conn, &all)?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Form {
    name: String,
    title: String,
    #[serde(default)]
    message: String,
    severity: Option<String>,
    /// Left out: the list in `targets`, or still to be chosen when that is empty.
    recipients: Option<Recipients>,
    #[serde(default)]
    targets: Vec<String>,
}

fn check(app: &App, id: String, form: Form) -> Result<Template, HttpError> {
    let name = clean(&form.name, 60).replace('\n', " ");
    if name.is_empty() {
        return Err(bad("err_template_name"));
    }
    let title = clean(&form.title, 120);
    if title.is_empty() {
        return Err(bad("err_title"));
    }
    let recipients =
        form.recipients.unwrap_or(if form.targets.is_empty() { Recipients::Choose } else { Recipients::List });
    // "Everyone" or "still to be chosen" next to a list, or a list of nobody: not guessed at.
    if (recipients == Recipients::List) == form.targets.is_empty() {
        return Err(bad("err_template_recipients"));
    }
    Ok(Template {
        id,
        name,
        title,
        message: clean(&form.message, 1500),
        severity: check_severity(form.severity.as_deref())?,
        recipients,
        targets: check_targets(app, &form.targets)?,
    })
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
fn full() -> HttpError {
    (StatusCode::CONFLICT, i18n::en("err_templates_max"))
}

/// Puts a template in the place of the one with its id, or behind the others.
fn put(all: &mut Vec<Template>, new: Template) -> Result<(), HttpError> {
    if all.iter().any(|x| x.id != new.id && same(&x.name, &new.name)) {
        return Err((StatusCode::CONFLICT, i18n::en("err_template_exists")));
    }
    match all.iter().position(|x| x.id == new.id) {
        Some(at) => all[at] = new,
        None if all.len() >= MAX => return Err(full()),
        None => all.push(new),
    }
    Ok(())
}

/// Adds the examples whose names are not taken, all of them or none.
fn add_examples(all: &mut Vec<Template>, language: &str) -> Result<(), HttpError> {
    let mut new = examples(language);
    new.retain(|x| !all.iter().any(|y| same(&y.name, &x.name)));
    if all.len() + new.len() > MAX {
        return Err(full());
    }
    for x in &mut new {
        x.id = uuid::Uuid::new_v4().to_string();
    }
    all.append(&mut new);
    Ok(())
}

fn missing() -> HttpError {
    (StatusCode::NOT_FOUND, i18n::en("err_not_found"))
}

/// Changes the list, stores it and answers with it.
fn with(app: &App, change: impl FnOnce(&mut Vec<Template>, &str) -> Result<(), HttpError>) -> Api {
    let language = app.settings.read().unwrap().language.clone();
    let db = app.db.lock().unwrap();
    let before = list(&db, &language).map_err(internal)?;
    let mut all = before.clone();
    change(&mut all, &language)?;
    if all != before {
        save(&db, &all).map_err(internal)?;
    }
    Ok(Json(json!({"templates": all, "max": MAX})))
}

pub async fn get(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    with(&app, |_, _| Ok(()))
}

pub async fn create(State(app): State<App>, headers: HeaderMap, Json(form): Json<Form>) -> Api {
    admin(&app, &headers)?;
    let new = check(&app, uuid::Uuid::new_v4().to_string(), form)?;
    with(&app, |all, _| put(all, new))
}

pub async fn update(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>, Json(form): Json<Form>) -> Api {
    admin(&app, &headers)?;
    let new = check(&app, id, form)?;
    with(&app, |all, _| if all.iter().any(|x| x.id == new.id) { put(all, new) } else { Err(missing()) })
}

pub async fn remove(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    admin(&app, &headers)?;
    with(&app, |all, _| {
        let at = all.iter().position(|x| x.id == id).ok_or_else(missing)?;
        all.remove(at);
        Ok(())
    })
}

#[derive(Deserialize)]
pub struct Move {
    /// Places to move it: negative to the front.
    by: i64,
}

pub async fn shift(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>, Json(m): Json<Move>) -> Api {
    admin(&app, &headers)?;
    with(&app, |all, _| {
        let at = all.iter().position(|x| x.id == id).ok_or_else(missing)?;
        let to = (at as i64).saturating_add(m.by).clamp(0, all.len() as i64 - 1) as usize;
        let moved = all.remove(at);
        all.insert(to, moved);
        Ok(())
    })
}

pub async fn add(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    with(&app, add_examples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Settings, Team, TeamUsers};

    fn named(name: &str) -> Template {
        Template {
            id: name.into(),
            name: name.into(),
            title: "t".into(),
            severity: "error".into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_new_server_shows_the_examples_in_its_language_until_they_are_changed() {
        let conn = store::open(":memory:").unwrap();
        assert!(list(&conn, "en").unwrap().is_empty(), "a server that was there before gets none by itself");
        start(&conn).unwrap();
        let (en, de) = (list(&conn, "en").unwrap(), list(&conn, "de").unwrap());
        assert_eq!((en.len(), de.len()), (EXAMPLES.len(), EXAMPLES.len()));
        assert_ne!(en[0].title, de[0].title);
        assert!(de.iter().all(|x| x.recipients == Recipients::Choose && x.targets.is_empty()));
        assert!(de.iter().all(|x| !x.name.starts_with("template_") && !x.message.starts_with("template_")));
        save(&conn, &de[1..]).unwrap();
        assert_eq!(list(&conn, "en").unwrap(), de[1..], "from then on they are the admin's own");
        save(&conn, &[]).unwrap();
        assert!(list(&conn, "en").unwrap().is_empty(), "all deleted: they do not come back");
    }

    #[test]
    fn fifty_templates_with_a_name_each() {
        let mut all = Vec::new();
        for n in 0..MAX {
            put(&mut all, named(&format!("T{n}"))).unwrap();
        }
        assert_eq!(put(&mut all, named("one more")).unwrap_err().1, i18n::en("err_templates_max"));
        put(&mut all, Template { title: "new".into(), ..named("T3") }).unwrap();
        assert_eq!((all.len(), all[3].title.as_str()), (MAX, "new"), "changed in its place");
        let taken = Template { id: "T4".into(), ..named("t3") };
        assert_eq!(put(&mut all, taken).unwrap_err().1, i18n::en("err_template_exists"));
        assert!(add_examples(&mut all, "en").is_err());
        assert_eq!(all.len(), MAX, "none of them rather than some");
        all.truncate(2);
        add_examples(&mut all, "en").unwrap();
        add_examples(&mut all, "en").unwrap();
        assert_eq!(all.len(), 2 + EXAMPLES.len(), "not twice");
    }

    #[test]
    fn a_list_of_nobody_never_means_everyone() {
        let conn = store::open(":memory:").unwrap();
        store::kv_set(&conn, KEY, r#"[{"name":"a","recipients":"list","targets":[]},{"name":"b"}]"#).unwrap();
        let all = list(&conn, "en").unwrap();
        assert!(all.iter().all(|x| x.recipients == Recipients::Choose));
    }

    #[test]
    fn a_renamed_group_is_followed_and_one_in_use_is_found() {
        let conn = store::open(":memory:").unwrap();
        let team = Team { id: "1".into(), name: "Alt".into(), targets: vec!["host:PC-1".into()], shared: false };
        store::save_team(&conn, &team).unwrap();
        let mine = Template {
            recipients: Recipients::List,
            targets: vec!["team:ALT".into(), "host:PC-9".into()],
            ..named("Mail")
        };
        save(&conn, &[named("other"), mine]).unwrap();
        let users = TeamUsers { settings: Settings::default(), alarm_rules: vec![], monitoring_rules: vec![] };
        let renamed = Team { name: "Neu".into(), ..team };
        store::save_team_everywhere(&conn, &renamed, Some("Alt"), &users).unwrap();
        assert_eq!(targets(&conn).unwrap(), ["team:Neu", "host:PC-9"]);
        assert_eq!(naming(&conn, "neu").unwrap().as_deref(), Some("Mail"), "so it cannot be deleted");
        assert_eq!(naming(&conn, "Alt").unwrap(), None);
    }
}
