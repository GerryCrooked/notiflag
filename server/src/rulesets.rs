//! The two kinds of rules as lists: the rules of the silent alarm (who raises the alarm decides
//! who gets it) and the rules for monitoring events (the event decides text and recipients).
//! Both are kept in memory for matching, changed one by one in the web UI, and exported and
//! imported as JSON files, for example to prepare many rules with a script or an AI assistant.

use crate::store::{self, AlarmRule, Rule};
use crate::{actor, admin, bad, check_severity, check_targets, clean, internal, Api, App, HttpError};
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tracing::info;

/// Rules of each kind at most.
pub const MAX_RULES: usize = 5000;
/// Keywords per rule at most, and their length.
pub const MAX_TAGS: usize = 10;
pub const MAX_TAG_LEN: usize = 40;
/// Lengths in a rule at most. The JSON schema is built from these too (see `ai_template`).
pub const MAX_ID: usize = 40;
pub const MAX_NAME: usize = 60;
pub const MAX_PATTERN: usize = 200;
pub const MAX_TITLE: usize = 120;
pub const MAX_MESSAGE: usize = 1500;

/// Keywords as stored: lower case, `a-z 0-9 - _ .`, each once, at most [`MAX_TAGS`].
pub fn clean_tags(tags: &[String]) -> Result<Vec<String>, HttpError> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_lowercase();
        if tag.is_empty() {
            continue;
        }
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c);
        if tag.chars().count() > MAX_TAG_LEN || !tag.chars().all(allowed) {
            return Err(bad("err_rule_tag"));
        }
        if !out.contains(&tag) {
            out.push(tag);
        }
    }
    if out.len() > MAX_TAGS {
        return Err(bad("err_rule_tags_max"));
    }
    Ok(out)
}

/// What differs between the two kinds of rules.
pub trait Kind: Send + Sync + 'static {
    type R: Serialize + DeserializeOwned + Clone + Send + Sync + 'static;
    /// `format` in exported files.
    const FORMAT: &'static str;
    /// Version of the export format; files of this version and older are read.
    const VERSION: u64;
    /// Start of the exported file name.
    const FILE: &'static str;
    /// For the log.
    const LABEL: &'static str;
    /// How the kind is named in the database (kept states of the list).
    const NAME: &'static str;
    /// The format of the other kind of rules, and the error for a file of that kind.
    const OTHER_FORMAT: &'static str;
    const WRONG_KIND: &'static str;
    fn id(r: &Self::R) -> &str;
    fn set_id(r: &mut Self::R, id: String);
    /// A name that must be unique among the rules (lower case), if the kind has one.
    fn unique(r: &Self::R) -> Option<String>;
    /// How a rule is named in messages: its name, or its pattern without one.
    fn label(r: &Self::R) -> String;
    /// What matches a rule of a file to one in the list when importing with `sync`: the name of a
    /// silent alarm rule, the pattern (both without case) and the source of a monitoring rule.
    fn key(r: &Self::R) -> String;
    fn tags(r: &mut Self::R) -> &mut Vec<String>;
    /// Every recipient the rule names, for the display names in exported files.
    fn targets(r: &Self::R) -> Vec<String>;
    /// Checks one rule and brings it into its stored form.
    fn check(app: &App, r: &mut Self::R) -> Result<(), HttpError>;
    /// The same for a rule out of an earlier state of the list.
    fn check_kept(app: &App, r: &mut Self::R) -> Result<(), HttpError> {
        Self::check(app, r)
    }
    /// The part of [`Kind::check`] that needs no running server.
    fn tidy(r: &mut Self::R) -> Result<(), HttpError>;
    fn folder(r: &Self::R) -> &str;
    fn set_folder(r: &mut Self::R, folder: String);
    fn enabled(r: &Self::R) -> bool;
    fn set_enabled(r: &mut Self::R, on: bool);
    fn current(app: &App) -> Arc<Vec<Self::R>>;
    /// Stores the complete list and puts it in place for matching.
    fn store(app: &App, rules: Vec<Self::R>) -> Result<(), HttpError>;
    /// What only a running server knows about files: names in them become ids, and back.
    fn from_file(_: &App, _: &mut Self::R) -> Result<(), HttpError> {
        Ok(())
    }
    fn to_file(_: &App, _: &mut [Self::R]) -> Result<(), HttpError> {
        Ok(())
    }
    /// Names of deleted integrations that rules may still name, by id.
    fn gone(_: &App) -> Result<Option<Value>, HttpError> {
        Ok(None)
    }
    /// Fields newer than some scripts and files: left out (`given` is the rule as it was sent),
    /// they stay as they are in `old`.
    fn keep_unnamed(_: &Self::R, _: &Value, _: &mut Self::R) {}
    /// The rules of the list that never apply, because an earlier one takes their place.
    fn never(app: &App, rules: &[Self::R]) -> Vec<crate::shadow::Never>;
}

pub struct Alarm;
pub struct Monitoring;

impl Kind for Alarm {
    type R = AlarmRule;
    const FORMAT: &'static str = "notiflag-alarm-rules";
    const VERSION: u64 = 1;
    const FILE: &'static str = "notiflag-alarm-rules";
    const LABEL: &'static str = "silent alarm rules";
    const NAME: &'static str = "alarm";
    const OTHER_FORMAT: &'static str = Monitoring::FORMAT;
    const WRONG_KIND: &'static str = "err_import_is_monitoring";
    fn id(r: &AlarmRule) -> &str {
        &r.id
    }
    fn set_id(r: &mut AlarmRule, id: String) {
        r.id = id;
    }
    fn unique(r: &AlarmRule) -> Option<String> {
        Some(r.name.to_lowercase())
    }
    fn label(r: &AlarmRule) -> String {
        r.name.clone()
    }
    fn key(r: &AlarmRule) -> String {
        r.name.trim().to_lowercase()
    }
    fn tags(r: &mut AlarmRule) -> &mut Vec<String> {
        &mut r.tags
    }
    fn targets(r: &AlarmRule) -> Vec<String> {
        crate::alarm::rule_targets(r).cloned().collect()
    }
    fn check(app: &App, r: &mut AlarmRule) -> Result<(), HttpError> {
        crate::alarm::check_rule(app, r)?;
        r.folder = folder(&r.folder)?;
        Ok(())
    }
    fn tidy(r: &mut AlarmRule) -> Result<(), HttpError> {
        crate::alarm::tidy_rule(r)?;
        r.folder = folder(&r.folder)?;
        Ok(())
    }
    fn folder(r: &AlarmRule) -> &str {
        &r.folder
    }
    fn set_folder(r: &mut AlarmRule, folder: String) {
        r.folder = folder;
    }
    fn enabled(r: &AlarmRule) -> bool {
        r.enabled
    }
    fn set_enabled(r: &mut AlarmRule, on: bool) {
        r.enabled = on;
    }
    fn current(app: &App) -> Arc<Vec<AlarmRule>> {
        app.alarm_rules.read().unwrap().clone()
    }
    fn store(app: &App, mut rules: Vec<AlarmRule>) -> Result<(), HttpError> {
        arrange::<Self>(&mut rules);
        // Memory changes under the same lock, so that nobody sees one without the other.
        let db = app.db.lock().unwrap();
        store::save_alarm_rules(&db, &rules).map_err(internal)?;
        *app.alarm_rules.write().unwrap() = Arc::new(rules);
        Ok(())
    }
    fn never(app: &App, rules: &[AlarmRule]) -> Vec<crate::shadow::Never> {
        crate::shadow::alarm(rules, &app.teams.read().unwrap())
    }
}

impl Kind for Monitoring {
    type R = Rule;
    const FORMAT: &'static str = "notiflag-monitoring-rules";
    /// 2 (0.14): `name` and `source`. An older server refuses such files, instead of taking a rule
    /// for one integration as a rule for all of them.
    const VERSION: u64 = 2;
    const FILE: &'static str = "notiflag-monitoring-rules";
    const LABEL: &'static str = "monitoring rules";
    const NAME: &'static str = "monitoring";
    const OTHER_FORMAT: &'static str = Alarm::FORMAT;
    const WRONG_KIND: &'static str = "err_import_is_alarm";
    fn id(r: &Rule) -> &str {
        &r.id
    }
    fn set_id(r: &mut Rule, id: String) {
        r.id = id;
    }
    fn unique(_: &Rule) -> Option<String> {
        None
    }
    fn label(r: &Rule) -> String {
        if r.name.is_empty() {
            r.pattern.clone()
        } else {
            r.name.clone()
        }
    }
    fn key(r: &Rule) -> String {
        format!("{}\n{}", r.pattern.trim().to_lowercase(), r.source)
    }
    fn tags(r: &mut Rule) -> &mut Vec<String> {
        &mut r.tags
    }
    fn targets(r: &Rule) -> Vec<String> {
        r.targets.clone()
    }
    fn check(app: &App, r: &mut Rule) -> Result<(), HttpError> {
        tidy_monitoring(r)?;
        r.targets = check_targets(app, &r.targets)?;
        check_source(app, r)
    }
    /// Its integration may have been deleted since: the rule then fits nothing, and says so.
    fn check_kept(app: &App, r: &mut Rule) -> Result<(), HttpError> {
        tidy_monitoring(r)?;
        r.targets = check_targets(app, &r.targets)?;
        Ok(())
    }
    fn tidy(r: &mut Rule) -> Result<(), HttpError> {
        tidy_monitoring(r)
    }
    fn folder(r: &Rule) -> &str {
        &r.folder
    }
    fn set_folder(r: &mut Rule, folder: String) {
        r.folder = folder;
    }
    fn enabled(r: &Rule) -> bool {
        r.enabled
    }
    fn set_enabled(r: &mut Rule, on: bool) {
        r.enabled = on;
    }
    fn current(app: &App) -> Arc<Vec<Rule>> {
        app.monitoring_rules.read().unwrap().clone()
    }
    fn store(app: &App, mut rules: Vec<Rule>) -> Result<(), HttpError> {
        arrange::<Self>(&mut rules);
        // Memory changes under the same lock, so that nobody sees one without the other.
        let db = app.db.lock().unwrap();
        store::save_rules(&db, &rules).map_err(internal)?;
        *app.monitoring_rules.write().unwrap() = Arc::new(rules);
        Ok(())
    }
    fn from_file(app: &App, r: &mut Rule) -> Result<(), HttpError> {
        r.source = r.source.trim().to_string();
        if r.source.is_empty() {
            return Ok(());
        }
        let all = store::integrations(&app.db.lock().unwrap()).map_err(internal)?;
        r.source = source_id(&r.source, &all).map_err(|key| with_name(key, &r.source))?;
        Ok(())
    }
    fn to_file(app: &App, rules: &mut [Rule]) -> Result<(), HttpError> {
        if rules.iter().all(|r| r.source.is_empty()) {
            return Ok(());
        }
        let names = source_names(app)?;
        for r in rules.iter_mut() {
            if let Some(name) = names.get(&r.source) {
                r.source.clone_from(name);
            }
        }
        Ok(())
    }
    fn gone(app: &App) -> Result<Option<Value>, HttpError> {
        Ok(Some(json!(store::gone_sources(&app.db.lock().unwrap()).map_err(internal)?)))
    }
    fn keep_unnamed(old: &Rule, given: &Value, r: &mut Rule) {
        if given.get("name").is_none() {
            r.name.clone_from(&old.name);
        }
        if given.get("source").is_none() {
            r.source.clone_from(&old.source);
        }
    }
    fn never(_: &App, rules: &[Rule]) -> Vec<crate::shadow::Never> {
        crate::shadow::monitoring(rules)
    }
}

/// `key: value` for an error that names what it is about (see `translateError` in the web UI).
fn with_name(key: &str, name: &str) -> HttpError {
    (StatusCode::BAD_REQUEST, format!("{}: {name}", crate::i18n::en(key)))
}

/// The integration a file names: by its name, and by its id for lists taken from the API.
fn source_id(named: &str, all: &[store::Integration]) -> Result<String, &'static str> {
    if let Some(i) = all.iter().find(|i| i.id == named) {
        return Ok(i.id.clone());
    }
    let lower = named.to_lowercase();
    let mut found = all.iter().filter(|i| i.name.to_lowercase() == lower);
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one.id.clone()),
        (Some(_), Some(_)) => Err("err_rule_source_twice"),
        _ => Err("err_rule_source"),
    }
}

/// The names of all integrations by id, and of the deleted ones that rules still name.
fn source_names(app: &App) -> Result<std::collections::BTreeMap<String, String>, HttpError> {
    let db = app.db.lock().unwrap();
    let mut names = store::gone_sources(&db).map_err(internal)?;
    names.extend(store::integrations(&db).map_err(internal)?.into_iter().map(|i| (i.id, i.name)));
    Ok(names)
}

/// The integration of a rule must exist. One that has been deleted since may stay in the list (the
/// rule fits nothing), so that such a rule can still be changed, moved and brought back.
fn check_source(app: &App, r: &Rule) -> Result<(), HttpError> {
    let known = |id: &str| -> Result<bool, HttpError> {
        Ok(store::integrations(&app.db.lock().unwrap()).map_err(internal)?.iter().any(|i| i.id == id))
    };
    if r.source.is_empty() || Monitoring::current(app).iter().any(|x| x.source == r.source) || known(&r.source)? {
        return Ok(());
    }
    Err(with_name("err_rule_source", &r.source))
}

/// The part of the checks of a monitoring rule that needs no running server.
fn tidy_monitoring(r: &mut Rule) -> Result<(), HttpError> {
    r.name = clean(&r.name, MAX_NAME).replace('\n', " ");
    r.source = r.source.trim().to_string();
    r.pattern = clean(&r.pattern, MAX_PATTERN).replace('\n', " ");
    r.title = clean(&r.title, MAX_TITLE).replace('\n', " ");
    r.message = clean(&r.message, MAX_MESSAGE);
    if r.pattern.is_empty() || r.title.is_empty() {
        return Err(bad("err_rule"));
    }
    r.severity = if r.severity.trim().is_empty() { String::new() } else { check_severity(Some(r.severity.trim()))? };
    r.tags = clean_tags(&r.tags)?;
    r.folder = folder(&r.folder)?;
    Ok(())
}

/// A folder as stored, or why it cannot be used.
pub fn folder(raw: &str) -> Result<String, HttpError> {
    crate::tree::clean(raw).map_err(bad)
}

/// Puts the rules of each folder next to each other (see [`crate::tree`]): the list is then the
/// tree as it reads fully opened. Every list is arranged before it is stored or previewed.
pub fn arrange<K: Kind>(rules: &mut Vec<K::R>) {
    crate::tree::arrange(rules, |r| K::folder(r), |r, f| K::set_folder(r, f));
}

/// What the import would find wrong with these rules, apart from what needs a running server
/// (recipients that exist). For the examples of the AI template.
#[cfg(test)]
pub fn tidy_for_template<K: Kind>(rules: &mut [K::R]) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    for (n, r) in rules.iter_mut().enumerate() {
        if let Err(e) = K::tidy(r) {
            problems.push(format!("rule {n}: {e:?}"));
        }
    }
    problems.extend(tidy_list::<K>(rules).into_iter().map(|(n, e)| format!("rule {n}: {e:?}")));
    problems
}

/// Gives every rule an id of its own (keeping the ones that are fine) and checks the names.
/// Returns the position and the error of each rule whose name is taken.
fn tidy_list<K: Kind>(rules: &mut [K::R]) -> Vec<(usize, HttpError)> {
    let (mut ids, mut names, mut errors) = (HashSet::new(), HashSet::new(), Vec::new());
    for (n, r) in rules.iter_mut().enumerate() {
        let id = clean(K::id(r), MAX_ID);
        if id.is_empty() || !ids.insert(id.clone()) {
            let fresh = uuid::Uuid::new_v4().to_string();
            ids.insert(fresh.clone());
            K::set_id(r, fresh);
        } else {
            K::set_id(r, id);
        }
        if let Some(name) = K::unique(r) {
            if !names.insert(name) {
                errors.push((n, bad("err_alarm_rule_exists")));
            }
        }
    }
    errors
}

/// Keeps the state of the list before `rules` replace it, so the change can be undone. Returns
/// the id of the kept state, or nothing when the list stays the same.
fn keep<K: Kind>(
    app: &App,
    trigger: &str,
    by: &str,
    before: &[K::R],
    rules: &[K::R],
) -> Result<Option<i64>, HttpError> {
    let old = serde_json::to_string(before).map_err(internal)?;
    if old == serde_json::to_string(rules).map_err(internal)? {
        return Ok(None);
    }
    let id =
        store::save_snapshot(&app.db.lock().unwrap(), K::NAME, trigger, by, before.len(), &old).map_err(internal)?;
    Ok(Some(id))
}

/// Stores a list that deletes or replaces rules, after keeping the list as it was.
fn store_undoable<K: Kind>(app: &App, trigger: &str, by: &str, rules: Vec<K::R>) -> Result<Option<i64>, HttpError> {
    let snapshot = keep::<K>(app, trigger, by, &K::current(app), &rules)?;
    K::store(app, rules)?;
    Ok(snapshot)
}

/// The rules that never apply, for the web UI: each with its place (from 1), and the earlier rule
/// that takes its place. It blocks nothing.
fn never<K: Kind>(app: &App, rules: &[K::R]) -> Value {
    let list: Vec<Value> = K::never(app, rules)
        .into_iter()
        .map(|n| {
            let (r, by) = (&rules[n.rule], &rules[n.by]);
            json!({
                "id": K::id(r), "position": n.rule + 1, "rule": K::label(r),
                "by_id": K::id(by), "by_position": n.by + 1, "by_rule": K::label(by),
            })
        })
        .collect();
    Value::Array(list)
}

/// The list as it is now, with the rules that never apply and its fingerprint: an undo sends it
/// back, so it only happens while the list is still as it was after the change.
fn listed<K: Kind>(app: &App) -> (Value, Value, String) {
    let rules = K::current(app);
    (json!(*rules), never::<K>(app, &rules), fingerprint(&rules))
}

/// Puts a checked rule at the end of a list of monitoring rules.
pub fn append_monitoring(rules: &mut Vec<Rule>, rule: Rule) -> Result<(), HttpError> {
    if rules.len() >= MAX_RULES {
        return Err(too_many());
    }
    rules.push(rule);
    arrange::<Monitoring>(rules);
    Ok(())
}

fn too_many() -> HttpError {
    (StatusCode::BAD_REQUEST, format!("{}: {MAX_RULES}", crate::i18n::en("err_rules_max")))
}

// ---- handlers ---------------------------------------------------------------------------------

pub async fn list<K: Kind>(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let (rules, never, base) = listed::<K>(&app);
    let mut answer = json!({"rules": rules, "never": never, "base": base, "max": MAX_RULES});
    if let Some(gone) = K::gone(&app)? {
        answer["gone_sources"] = gone;
    }
    Ok(Json(answer))
}

/// A rule as it was sent, and beside it the fields that were written: one left out is not the same
/// as an empty one (see [`Kind::keep_unnamed`]). `given` stands first: it only looks at the fields,
/// `rule` takes them.
#[derive(Deserialize)]
pub struct Sent<R> {
    #[serde(flatten)]
    given: Value,
    #[serde(flatten)]
    rule: R,
}

/// Adds a rule at the end, or changes the rule with this id in place.
async fn put_one<K: Kind>(app: &App, by: &str, id: Option<String>, sent: Sent<K::R>) -> Api {
    let Sent { given, mut rule } = sent;
    if let Some(old) = id.as_ref().and_then(|id| K::current(app).iter().find(|r| K::id(r) == id).cloned()) {
        K::keep_unnamed(&old, &given, &mut rule);
    }
    K::check(app, &mut rule)?;
    let mut rules = (*K::current(app)).clone();
    let at = match id {
        Some(id) => {
            let n = rules.iter().position(|r| K::id(r) == id).ok_or_else(not_found)?;
            K::set_id(&mut rule, id);
            rules[n] = rule;
            n
        }
        None => {
            if rules.len() >= MAX_RULES {
                return Err(too_many());
            }
            K::set_id(&mut rule, String::new());
            rules.push(rule);
            rules.len() - 1
        }
    };
    if let Some((_, e)) = tidy_list::<K>(&mut rules).into_iter().next() {
        return Err(e);
    }
    // The saved rule itself, as before 0.11 (scripts read its id), and the whole list for the web UI.
    let mut answer = serde_json::to_value(&rules[at]).map_err(internal)?;
    K::store(app, rules)?;
    info!(by = %by, kind = K::LABEL, "rule saved");
    let (rules, never, base) = listed::<K>(app);
    (answer["rules"], answer["never"], answer["base"]) = (rules, never, json!(base));
    Ok(Json(answer))
}

pub async fn create<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(rule): Json<Sent<K::R>>) -> Api {
    let by = actor(&app, &headers)?;
    put_one::<K>(&app, &by, None, rule).await
}

pub async fn update<K: Kind>(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(rule): Json<Sent<K::R>>,
) -> Api {
    let by = actor(&app, &headers)?;
    put_one::<K>(&app, &by, Some(id), rule).await
}

pub async fn delete_one<K: Kind>(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    let by = actor(&app, &headers)?;
    let mut rules = (*K::current(&app)).clone();
    let before = rules.len();
    rules.retain(|r| K::id(r) != id);
    if rules.len() == before {
        return Err(not_found());
    }
    let snapshot = store_undoable::<K>(&app, "delete", &by, rules)?;
    info!(by = %by, kind = K::LABEL, "rule deleted");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"ok": true, "snapshot": snapshot, "rules": rules, "never": never, "base": base})))
}

#[derive(Deserialize)]
pub struct DeleteForm {
    ids: Vec<String>,
}

/// Deletes several rules at once, for example everything a filter shows.
pub async fn delete_many<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(form): Json<DeleteForm>) -> Api {
    let by = actor(&app, &headers)?;
    let gone: HashSet<&str> = form.ids.iter().map(String::as_str).collect();
    let mut rules = (*K::current(&app)).clone();
    let before = rules.len();
    rules.retain(|r| !gone.contains(K::id(r)));
    let deleted = before - rules.len();
    let snapshot = store_undoable::<K>(&app, "delete_shown", &by, rules)?;
    info!(by = %by, kind = K::LABEL, deleted, "rules deleted");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"deleted": deleted, "rules": rules, "never": never, "base": base, "snapshot": snapshot})))
}

#[derive(Deserialize)]
pub struct MoveForm {
    id: String,
    /// The position the rule ends up at, counted from 0.
    to: usize,
}

pub async fn move_one<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(form): Json<MoveForm>) -> Api {
    let by = actor(&app, &headers)?;
    let mut rules = (*K::current(&app)).clone();
    let from = rules.iter().position(|r| K::id(r) == form.id).ok_or_else(not_found)?;
    let rule = rules.remove(from);
    rules.insert(form.to.min(rules.len()), rule);
    K::store(&app, rules)?;
    info!(by = %by, kind = K::LABEL, "rule moved");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"rules": rules, "never": never, "base": base})))
}

#[derive(Deserialize, Default)]
pub struct ArrangeForm {
    /// The rules to move, in any order: they keep their order among each other. Or:
    #[serde(default)]
    ids: Vec<String>,
    /// a whole folder, with its sub-folders.
    #[serde(default)]
    folder: String,
    /// The folder they go into, "" for the top.
    #[serde(default)]
    into: String,
    /// They go in front of this rule. Without one, to the end of `into`.
    #[serde(default)]
    before: String,
    /// The folder moved gets this name (to rename it).
    #[serde(default)]
    name: String,
    /// The folder moved keeps its place (with `name`: renaming only).
    #[serde(default)]
    keep: bool,
    /// Without it, nothing is stored: the answer says which rules would then never apply.
    #[serde(default)]
    apply: bool,
    /// The fingerprint of the list the move was planned on.
    #[serde(default)]
    base: String,
}

/// The list after a move of rules or of a folder (see [`ArrangeForm`]), arranged.
fn rearrange<K: Kind>(current: &[K::R], f: &ArrangeForm) -> Result<Vec<K::R>, HttpError> {
    use crate::tree::{depth, join, split, within, MAX_DEPTH, SEP};
    let into = folder(&f.into)?;
    let (mut rest, mut moving): (Vec<K::R>, Vec<K::R>) = (Vec::new(), Vec::new());
    // Where the first rule moved was, among the rules that stay.
    let mut was = None;
    if !f.folder.trim().is_empty() {
        let mut from = folder(&f.folder)?;
        // As the rules spell it (folders are told apart without regard to case).
        let skip = from.chars().count();
        if let Some(r) = current.iter().find(|r| within(K::folder(r), &from)) {
            from = K::folder(r).chars().take(skip).collect();
        }
        if within(&into, &from) {
            return Err(bad("err_folder_into_itself"));
        }
        let name = if f.name.trim().is_empty() { split(&from).1.to_string() } else { folder(&f.name)? };
        if name.contains(SEP) {
            return Err(bad("err_folder_name"));
        }
        let target = join(&into, &name);
        for r in current {
            if within(K::folder(r), &from) {
                let below: String = K::folder(r).chars().skip(skip).collect();
                let new = format!("{target}{below}");
                if depth(&new) > MAX_DEPTH {
                    return Err(bad("err_folder_depth"));
                }
                let mut r = r.clone();
                K::set_folder(&mut r, new);
                was.get_or_insert(rest.len());
                moving.push(r);
            } else {
                rest.push(r.clone());
            }
        }
    } else {
        let ids: HashSet<&str> = f.ids.iter().map(String::as_str).collect();
        for r in current {
            if ids.contains(K::id(r)) {
                let mut r = r.clone();
                K::set_folder(&mut r, into.clone());
                was.get_or_insert(rest.len());
                moving.push(r);
            } else {
                rest.push(r.clone());
            }
        }
        if moving.len() != ids.len() {
            return Err(not_found());
        }
    }
    if moving.is_empty() {
        return Err(not_found());
    }
    let at = if f.keep {
        was.unwrap_or(rest.len())
    } else if !f.before.is_empty() {
        // In front of a rule that moves itself (the first rule of a folder dropped in front of
        // that folder): the place it leaves, in front of the next rule that stays.
        let from = current.iter().position(|r| K::id(r) == f.before).ok_or_else(not_found)?;
        let moved: HashSet<&str> = moving.iter().map(K::id).collect();
        match current[from..].iter().find(|r| !moved.contains(K::id(r))) {
            Some(next) => rest.iter().position(|r| K::id(r) == K::id(next)).ok_or_else(not_found)?,
            None => rest.len(),
        }
    } else {
        // The end of `into`; a folder that has no rules yet starts at the end of its parent.
        let mut probe = into.clone();
        loop {
            if let Some(last) = rest.iter().rposition(|r| within(K::folder(r), &probe)) {
                break last + 1;
            }
            if probe.is_empty() {
                break rest.len();
            }
            probe = split(&probe).0.to_string();
        }
    };
    rest.splice(at..at, moving);
    arrange::<K>(&mut rest);
    Ok(rest)
}

/// POST {rules}/arrange: moves rules or a whole folder, into another folder or within one, or
/// renames a folder. Before it is applied, the answer says which rules would then never apply.
pub async fn arrange_rules<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(form): Json<ArrangeForm>) -> Api {
    let by = actor(&app, &headers)?;
    let current = K::current(&app);
    let base = fingerprint(&current);
    if form.apply && !form.base.is_empty() && form.base != base {
        return Err((StatusCode::CONFLICT, crate::i18n::en("err_import_stale")));
    }
    let rules = rearrange::<K>(&current, &form)?;
    let already: HashSet<String> =
        K::never(&app, &current).iter().map(|n| K::id(&current[n.rule]).to_string()).collect();
    let newly: Vec<Value> = match never::<K>(&app, &rules) {
        Value::Array(list) => list.into_iter().filter(|x| !already.contains(x["id"].as_str().unwrap_or(""))).collect(),
        _ => Vec::new(),
    };
    if !form.apply {
        return Ok(Json(json!({"applied": false, "new_never": newly, "base": base})));
    }
    K::store(&app, rules)?;
    info!(by = %by, kind = K::LABEL, "rules arranged");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"applied": true, "new_never": newly, "rules": rules, "never": never, "base": base})))
}

#[derive(Deserialize)]
pub struct BulkForm {
    ids: Vec<String>,
    /// `on`, `off` or `tag`.
    action: String,
    #[serde(default)]
    tag: String,
}

/// POST {rules}/bulk: switches these rules on or off, or gives them a keyword (a folder, or what
/// a filter shows). The list before is kept, so it can be undone.
pub async fn bulk<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(form): Json<BulkForm>) -> Api {
    let by = actor(&app, &headers)?;
    let ids: HashSet<&str> = form.ids.iter().map(String::as_str).collect();
    let mut rules = (*K::current(&app)).clone();
    let mut changed = 0;
    match form.action.as_str() {
        "on" | "off" => {
            let on = form.action == "on";
            for r in rules.iter_mut().filter(|r| ids.contains(K::id(r))) {
                if K::enabled(r) != on {
                    K::set_enabled(r, on);
                    changed += 1;
                }
            }
        }
        "tag" => {
            let tag = clean_tags(std::slice::from_ref(&form.tag))?.pop().ok_or_else(|| bad("err_rule_tag"))?;
            for r in rules.iter_mut().filter(|r| ids.contains(K::id(r))) {
                let tags = K::tags(r);
                if !tags.contains(&tag) {
                    if tags.len() >= MAX_TAGS {
                        return Err(bad("err_rule_tags_max"));
                    }
                    tags.push(tag.clone());
                    changed += 1;
                }
            }
        }
        _ => return Err(bad("err_bulk_action")),
    }
    let snapshot = store_undoable::<K>(&app, "bulk", &by, rules)?;
    info!(by = %by, kind = K::LABEL, action = %form.action, changed, "rules changed together");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"changed": changed, "snapshot": snapshot, "rules": rules, "never": never, "base": base})))
}

#[derive(Deserialize)]
pub struct ReplaceForm<R> {
    rules: Vec<Sent<R>>,
}

/// Replaces all rules, in their order (the API of 0.10 for the rules of the silent alarm).
pub async fn replace<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(form): Json<ReplaceForm<K::R>>) -> Api {
    let by = actor(&app, &headers)?;
    if form.rules.len() > MAX_RULES {
        return Err(too_many());
    }
    let current = K::current(&app);
    let before: HashMap<&str, &K::R> = current.iter().map(|r| (K::id(r), r)).collect();
    let mut rules = Vec::new();
    for Sent { given, rule: mut r } in form.rules {
        if let Some(old) = before.get(K::id(&r)) {
            K::keep_unnamed(old, &given, &mut r);
        }
        K::check(&app, &mut r)?;
        rules.push(r);
    }
    if let Some((_, e)) = tidy_list::<K>(&mut rules).into_iter().next() {
        return Err(e);
    }
    let count = rules.len();
    let snapshot = store_undoable::<K>(&app, "replace", &by, rules)?;
    info!(by = %by, kind = K::LABEL, rules = count, "rules replaced");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"rules": rules, "never": never, "base": base, "snapshot": snapshot})))
}

/// The rules as a file to keep, edit and import again.
pub async fn export<K: Kind>(State(app): State<App>, headers: HeaderMap) -> Result<Response, HttpError> {
    let by = actor(&app, &headers)?;
    let rules = K::current(&app);
    export_file::<K>(&app, &by, &rules)
}

#[derive(Deserialize)]
pub struct IdsForm {
    ids: Vec<String>,
}

/// POST {rules}/export {ids}: only these rules, in their order (a folder, or what a filter shows).
pub async fn export_some<K: Kind>(
    State(app): State<App>,
    headers: HeaderMap,
    Json(form): Json<IdsForm>,
) -> Result<Response, HttpError> {
    let by = actor(&app, &headers)?;
    let ids: HashSet<&str> = form.ids.iter().map(String::as_str).collect();
    let rules: Vec<K::R> = K::current(&app).iter().filter(|r| ids.contains(K::id(r))).cloned().collect();
    export_file::<K>(&app, &by, &rules)
}

fn export_file<K: Kind>(app: &App, by: &str, rules: &[K::R]) -> Result<Response, HttpError> {
    let mut rules = rules.to_vec();
    K::to_file(app, &mut rules)?;
    let known = { crate::entra::names(&app.db.lock().unwrap()) }.map_err(internal)?;
    let mut names = serde_json::Map::new();
    for target in rules.iter().flat_map(K::targets) {
        if let Some(name) = known.get(&target).and_then(|v| v["name"].as_str()).filter(|n| !n.is_empty()) {
            names.insert(target, json!(name));
        }
    }
    let product = app.ext.as_ref().map_or("Notiflag", |e| e.product);
    let file = json!({
        "format": K::FORMAT,
        "version": K::VERSION,
        "exported_at": timestamp(),
        "exported_by": format!("{product} {}", crate::VERSION),
        "names": names,
        "rules": rules,
    });
    info!(by = %by, kind = K::LABEL, rules = rules.len(), "rules exported");
    let name = format!("{}-{}.json", K::FILE, &timestamp()[..10]);
    let body = serde_json::to_string_pretty(&file).map_err(internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        ],
        body,
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct ImportForm {
    /// The file as it was read: an exported file, or just the list of rules.
    file: Value,
    /// `replace` (the default), `append`, or `sync`: update the rules of the list that the file
    /// names, add the new ones at the end and leave the others alone.
    #[serde(default)]
    mode: String,
    /// With `sync`: also delete the rules of the list that the file does not name.
    #[serde(default)]
    delete_missing: bool,
    /// The `base` of the preview. When the list has changed since, nothing is stored.
    #[serde(default)]
    base: String,
    /// A keyword for every imported rule, to find (and delete) them again.
    #[serde(default)]
    tag: String,
    /// Without it nothing is stored: the answer only says what would happen.
    #[serde(default)]
    apply: bool,
}

/// One problem found in an imported file. `index` counts the rules in the file from 0.
#[derive(Serialize, Debug, PartialEq)]
pub struct Problem {
    pub index: Option<usize>,
    pub rule: String,
    pub error: String,
}

/// The rules of an imported file, or what is wrong with the file as a whole.
pub fn read_file<K: Kind>(file: &Value) -> Result<Vec<Result<K::R, String>>, String> {
    let list = match file {
        Value::Array(list) => list,
        Value::Object(o) => {
            match o.get("format").and_then(Value::as_str) {
                Some(f) if f == K::OTHER_FORMAT => return Err(crate::i18n::en(K::WRONG_KIND)),
                Some(f) if f != K::FORMAT => return Err(crate::i18n::en("err_import_format")),
                _ => {}
            }
            if o.get("version").and_then(Value::as_u64).is_some_and(|v| v > K::VERSION) {
                return Err(crate::i18n::en("err_import_version"));
            }
            o.get("rules").and_then(Value::as_array).ok_or_else(|| crate::i18n::en("err_import_rules"))?
        }
        _ => return Err(crate::i18n::en("err_import_rules")),
    };
    Ok(list.iter().map(|v| serde_json::from_value::<K::R>(v.clone()).map_err(|e| e.to_string())).collect())
}

/// The rules of an imported file as they were written, to tell a field left out from an empty one
/// (`"folder": ""` names the top).
pub fn as_given(file: &Value) -> &[Value] {
    match file {
        Value::Array(list) => list,
        Value::Object(o) => o.get("rules").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default(),
        _ => &[],
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Replace,
    Append,
    Sync,
}

/// A rule of the file that updates one of the list: where it is in the file, and each field that changes.
#[derive(Serialize, Debug, PartialEq)]
pub struct Change {
    pub index: usize,
    pub rule: String,
    pub fields: Vec<FieldChange>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct FieldChange {
    pub field: String,
    pub old: Value,
    pub new: Value,
}

/// A short fingerprint of a list, so an import can tell whether the list changed since its preview.
pub fn fingerprint<T: Serialize>(rules: &[T]) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_string(rules).unwrap_or_default().hash(&mut h);
    format!("{:016x}", h.finish())
}

/// The fields in which two rules differ (the id does not count).
fn changed_fields<T: Serialize>(old: &T, new: &T) -> Vec<FieldChange> {
    let (Ok(Value::Object(old)), Ok(Value::Object(new))) = (serde_json::to_value(old), serde_json::to_value(new))
    else {
        return Vec::new();
    };
    let mut fields: Vec<&String> = old.keys().chain(new.keys()).filter(|k| k.as_str() != "id").collect();
    fields.sort();
    fields.dedup();
    fields
        .into_iter()
        .filter_map(|f| {
            let (o, n) = (old.get(f).cloned().unwrap_or(Value::Null), new.get(f).cloned().unwrap_or(Value::Null));
            (o != n).then(|| FieldChange { field: f.clone(), old: o, new: n })
        })
        .collect()
}

/// Keywords that imports gave a rule (the standard `import-<date>`, and the keyword of this
/// import): a sync keeps them, so the same file imported twice changes nothing.
fn import_tags<'a>(tags: &'a [String], this: Option<&'a str>) -> impl Iterator<Item = &'a String> {
    tags.iter().filter(move |t| t.starts_with("import-") || Some(t.as_str()) == this)
}

pub async fn import<K: Kind>(State(app): State<App>, headers: HeaderMap, Json(form): Json<ImportForm>) -> Api {
    let by = actor(&app, &headers)?;
    let mode = match form.mode.as_str() {
        "" | "replace" => Mode::Replace,
        "append" => Mode::Append,
        "sync" => Mode::Sync,
        _ => return Err(bad("err_import_mode")),
    };
    let tag = clean_tags(std::slice::from_ref(&form.tag))?.pop();
    let current = K::current(&app);
    let base = fingerprint(&current);
    if form.apply && !form.base.is_empty() && form.base != base {
        return Err((StatusCode::CONFLICT, crate::i18n::en("err_import_stale")));
    }
    let parsed = match read_file::<K>(&form.file) {
        Ok(parsed) => parsed,
        Err(error) => {
            let problem = Problem { index: None, rule: String::new(), error };
            return Ok(Json(json!({
                "applied": false, "mode": form.mode, "total": 0, "before": current.len(), "after": current.len(),
                "problems": [problem], "new": 0, "changed": [], "unchanged": 0, "missing": [], "delete_missing": false,
                "base": base, "never": [],
            })));
        }
    };
    let outcome = plan::<K>(&app, &current, parsed, as_given(&form.file), mode, tag.as_deref(), form.delete_missing);
    let Plan { rules, mut problems, total, new, changes, unchanged, missing, skipped } = outcome;
    // Every rule in the file counts, also those with problems: they are meant to be fixed.
    let after = rules.len() + skipped;
    if after > MAX_RULES {
        problems.push(Problem { index: None, rule: String::new(), error: too_many().1 });
    }
    problems.sort_by_key(|p| p.index);
    let applied = form.apply && problems.is_empty();
    let mut rules = rules;
    arrange::<K>(&mut rules);
    let count = rules.len();
    // Rules of the list after the import that would never apply: a warning, it blocks nothing.
    let never = never::<K>(&app, &rules);
    let mut snapshot = None;
    if applied {
        snapshot = store_undoable::<K>(&app, "import", &by, rules)?;
        info!(by = %by, kind = K::LABEL, imported = total, rules = count, mode = %form.mode, "rules imported");
    }
    Ok(Json(json!({
        "applied": applied, "mode": if form.mode.is_empty() { "replace" } else { form.mode.as_str() },
        "total": total, "before": current.len(), "after": if applied { count } else { after }, "problems": problems,
        "new": new, "changed": changes, "unchanged": unchanged, "missing": missing,
        "delete_missing": mode == Mode::Sync && form.delete_missing, "snapshot": snapshot,
        // Applied: the fingerprint of the new list, for the undo. Otherwise the one of the preview.
        "base": if applied { fingerprint(&K::current(&app)) } else { base },
        "never": never,
    })))
}

/// The kept states of the list, newest first: what changed it, when, by whom, and how many rules it had.
pub async fn snapshots<K: Kind>(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let list = { store::snapshots(&app.db.lock().unwrap(), K::NAME) }.map_err(internal)?;
    Ok(Json(json!({"snapshots": list, "kept": store::SNAPSHOTS_KEPT})))
}

/// Every group (`team:<name>`) a rule names that no longer exists.
fn missing_teams<T: Serialize>(rule: &T, teams: &[store::Team], out: &mut Vec<String>) {
    fn walk(v: &Value, teams: &[store::Team], out: &mut Vec<String>) {
        match v {
            Value::String(s) => {
                if let Some(name) = s.strip_prefix("team:") {
                    if !teams.iter().any(|t| t.name.eq_ignore_ascii_case(name))
                        && !out.iter().any(|o| o.eq_ignore_ascii_case(name))
                    {
                        out.push(name.to_string());
                    }
                }
            }
            Value::Array(list) => list.iter().for_each(|v| walk(v, teams, out)),
            Value::Object(map) => map.values().for_each(|v| walk(v, teams, out)),
            _ => {}
        }
    }
    if let Ok(v) = serde_json::to_value(rule) {
        walk(&v, teams, out);
    }
}

/// Puts a kept state back in place, order, keywords and on/off included. The list as it is now is
/// kept first, so the restore itself can be undone. When the state names something that is gone
/// since (a group deleted, the directory switched off), nothing changes and the answer says what.
/// A rule for a deleted integration comes back and fits nothing, as in the list.
#[derive(Deserialize, Default)]
pub struct RestoreForm {
    /// The fingerprint of the list right after the change to undo. When the list changed since,
    /// nothing is restored: the undo of that change would throw away what came after it.
    #[serde(default)]
    base: String,
}

pub async fn restore<K: Kind>(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    body: axum::body::Bytes,
) -> Api {
    let by = actor(&app, &headers)?;
    // Without a body (a state chosen from the list of earlier states) nothing is compared.
    let form = if body.is_empty() {
        RestoreForm::default()
    } else {
        Json::<RestoreForm>::from_bytes(&body).map_err(|e| (e.status(), e.body_text()))?.0
    };
    if !form.base.is_empty() && form.base != fingerprint(&K::current(&app)) {
        return Err((StatusCode::CONFLICT, crate::i18n::en("err_undo_stale")));
    }
    let raw =
        { store::snapshot_rules(&app.db.lock().unwrap(), K::NAME, id) }.map_err(internal)?.ok_or_else(not_found)?;
    let mut rules: Vec<K::R> = serde_json::from_str(&raw).map_err(internal)?;
    let teams = app.teams.read().unwrap().clone();
    let (mut problems, mut gone) = (Vec::new(), Vec::new());
    for (n, r) in rules.iter_mut().enumerate() {
        missing_teams(r, &teams, &mut gone);
        if let Err((_, error)) = K::check_kept(&app, r) {
            problems.push(Problem { index: Some(n), rule: K::label(r), error });
        }
    }
    for (n, error) in tidy_list::<K>(&mut rules) {
        problems.push(Problem { index: Some(n), rule: K::label(&rules[n]), error: error.1 });
    }
    if !problems.is_empty() {
        return Ok(Json(json!({"restored": false, "problems": problems, "missing_teams": gone})));
    }
    let count = rules.len();
    let snapshot = store_undoable::<K>(&app, "restore", &by, rules)?;
    info!(by = %by, kind = K::LABEL, state = id, rules = count, "rules restored");
    let (rules, never, base) = listed::<K>(&app);
    Ok(Json(json!({"restored": true, "rules": rules, "never": never, "base": base, "snapshot": snapshot})))
}

/// What an import makes of the list.
struct Plan<R> {
    rules: Vec<R>,
    problems: Vec<Problem>,
    total: usize,
    /// Rules of the file that are added.
    new: usize,
    /// Rules of the list that the file updates (sync only).
    changes: Vec<Change>,
    unchanged: usize,
    /// Rules of the list the file does not name: deleted when replacing, or with `delete_missing`.
    missing: Vec<String>,
    /// Rules of the file left out because of a problem that would be added once it is fixed.
    skipped: usize,
}

fn plan<K: Kind>(
    app: &App,
    current: &[K::R],
    parsed: Vec<Result<K::R, String>>,
    given: &[Value],
    mode: Mode,
    tag: Option<&str>,
    delete_missing: bool,
) -> Plan<K::R> {
    let total = parsed.len();
    let mut problems = Vec::new();
    // Names of a file become ids first: what a rule updates depends on them.
    let mut unknown: HashMap<usize, String> = HashMap::new();
    let mut parsed = parsed;
    for (n, rule) in parsed.iter_mut().enumerate() {
        if let Some((_, error)) = rule.as_mut().ok().and_then(|r| K::from_file(app, r).err()) {
            unknown.insert(n, error);
        }
    }
    // Each rule of the list by its key, to find the one a rule of the file updates.
    let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
    if mode == Mode::Sync {
        for (at, r) in current.iter().enumerate() {
            by_key.entry(K::key(r)).or_default().push(at);
        }
    }
    let mut in_file: HashMap<String, usize> = HashMap::new();
    if mode == Mode::Sync {
        for r in parsed.iter().flatten() {
            *in_file.entry(K::key(r)).or_default() += 1;
        }
    }
    let mut updates: HashMap<usize, K::R> = HashMap::new();
    let mut changes = Vec::new();
    let mut unchanged = 0;
    let mut added: Vec<(usize, K::R)> = Vec::new();
    // Rules of the file left out because of a problem that would be added once it is fixed: a name
    // twice in the file counts once, an update of a rule of the list not at all.
    let mut skipped = 0;
    let mut twice: HashSet<String> = HashSet::new();
    for (n, rule) in parsed.into_iter().enumerate() {
        let mut rule = match rule {
            Ok(rule) => rule,
            Err(error) => {
                let error = format!("{}: {error}", crate::i18n::en("err_import_rule_json"));
                problems.push(Problem { index: Some(n), rule: String::new(), error });
                skipped += 1;
                continue;
            }
        };
        if let Some(error) = unknown.remove(&n) {
            problems.push(Problem { index: Some(n), rule: K::label(&rule), error });
            skipped += 1;
            continue;
        }
        let key = K::key(&rule);
        let target = match mode {
            Mode::Sync => match by_key.get(&key).map(Vec::as_slice) {
                _ if in_file.get(&key).copied().unwrap_or(0) > 1 => {
                    if !by_key.contains_key(&key) && twice.insert(key.clone()) {
                        skipped += 1;
                    }
                    problems.push(Problem {
                        index: Some(n),
                        rule: K::label(&rule),
                        error: crate::i18n::en("err_import_ambiguous"),
                    });
                    continue;
                }
                Some([one]) => Some(*one),
                Some([_, _, ..]) => {
                    problems.push(Problem {
                        index: Some(n),
                        rule: K::label(&rule),
                        error: crate::i18n::en("err_import_ambiguous"),
                    });
                    continue;
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(at) = target {
            let old = &current[at];
            K::set_id(&mut rule, K::id(old).to_string());
            // A file that does not name a folder leaves the rule where it is.
            let written = given.get(n).unwrap_or(&Value::Null);
            if written.get("folder").is_none() {
                K::set_folder(&mut rule, K::folder(old).to_string());
            }
            K::keep_unnamed(old, written, &mut rule);
            let mut earlier = old.clone();
            let kept: Vec<String> = import_tags(K::tags(&mut earlier), tag).cloned().collect();
            for t in kept {
                if !K::tags(&mut rule).contains(&t) {
                    K::tags(&mut rule).push(t);
                }
            }
            if let Err((_, error)) = K::check(app, &mut rule) {
                problems.push(Problem { index: Some(n), rule: K::label(&rule), error });
                continue;
            }
            let fields = changed_fields(old, &rule);
            if fields.is_empty() {
                unchanged += 1;
            } else {
                changes.push(Change { index: n, rule: K::label(&rule), fields });
                updates.insert(at, rule);
            }
            continue;
        }
        if let Some(tag) = tag {
            if !K::tags(&mut rule).iter().any(|t| t == tag) {
                K::tags(&mut rule).push(tag.to_string());
            }
        }
        if mode != Mode::Replace {
            K::set_id(&mut rule, String::new());
        }
        match K::check(app, &mut rule) {
            Ok(()) => added.push((n, rule)),
            Err((_, error)) => {
                skipped += 1;
                problems.push(Problem { index: Some(n), rule: K::label(&rule), error });
            }
        }
    }
    let new = added.len();
    let mut missing = Vec::new();
    let mut rules: Vec<K::R> = Vec::new();
    match mode {
        Mode::Replace => missing.extend(current.iter().map(K::label)),
        Mode::Append => rules.extend(current.iter().cloned()),
        Mode::Sync => {
            for (at, r) in current.iter().enumerate() {
                if let Some(updated) = updates.remove(&at) {
                    rules.push(updated);
                } else if in_file.contains_key(&K::key(r)) {
                    rules.push(r.clone());
                } else {
                    missing.push(K::label(r));
                    if !delete_missing {
                        rules.push(r.clone());
                    }
                }
            }
        }
    }
    let kept = rules.len();
    let positions: Vec<usize> = added.iter().map(|(n, _)| *n).collect();
    rules.extend(added.into_iter().map(|(_, r)| r));
    for (at, (_, error)) in tidy_list::<K>(&mut rules) {
        let index = at.checked_sub(kept).map(|i| positions[i]);
        problems.push(Problem { index, rule: K::label(&rules[at]), error });
    }
    Plan { rules, problems, total, new, changes, unchanged, missing, skipped }
}

fn not_found() -> HttpError {
    (StatusCode::NOT_FOUND, crate::i18n::en("err_not_found"))
}

/// The current time as `2026-12-15T09:30:00Z`, without a date library.
pub fn timestamp() -> String {
    let t = store::now();
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monitoring rules named by their pattern, in a folder.
    fn tree(items: &[(&str, &str)]) -> Vec<Rule> {
        let mut rules: Vec<Rule> = items
            .iter()
            .map(|(p, f)| Rule {
                id: p.to_string(),
                pattern: p.to_string(),
                folder: f.to_string(),
                ..Default::default()
            })
            .collect();
        arrange::<Monitoring>(&mut rules);
        rules
    }
    fn read(rules: &[Rule]) -> Vec<String> {
        rules
            .iter()
            .map(|r| if r.folder.is_empty() { r.pattern.clone() } else { format!("{}:{}", r.folder, r.pattern) })
            .collect()
    }
    fn moved(rules: &[Rule], f: ArrangeForm) -> Result<Vec<String>, String> {
        rearrange::<Monitoring>(rules, &f).map(|r| read(&r)).map_err(|e| e.1)
    }

    #[test]
    fn rules_and_folders_move_and_the_list_stays_the_tree() {
        let list = tree(&[("a", ""), ("n1", "Nord"), ("e1", "Nord/EDV"), ("n2", "Nord"), ("s1", "Süd"), ("b", "")]);
        assert_eq!(read(&list), ["a", "Nord:n1", "Nord/EDV:e1", "Nord:n2", "Süd:s1", "b"]);
        // A rule into a folder, to its end.
        let f = ArrangeForm { ids: vec!["a".into()], into: "Süd".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["Nord:n1", "Nord/EDV:e1", "Nord:n2", "Süd:s1", "Süd:a", "b"]);
        // In front of a rule of another folder.
        let f = ArrangeForm { ids: vec!["b".into()], into: "Nord".into(), before: "n1".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["a", "Nord:b", "Nord:n1", "Nord/EDV:e1", "Nord:n2", "Süd:s1"]);
        // A whole folder, with its sub-folder, in front of a rule at the top.
        let f = ArrangeForm { folder: "nord".into(), before: "a".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["Nord:n1", "Nord/EDV:e1", "Nord:n2", "a", "Süd:s1", "b"]);
        // Into another folder: its levels move along.
        let f = ArrangeForm { folder: "Nord".into(), into: "Süd".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["a", "Süd:s1", "Süd/Nord:n1", "Süd/Nord/EDV:e1", "Süd/Nord:n2", "b"]);
        // Renamed where it is.
        let f = ArrangeForm {
            folder: "Nord/EDV".into(),
            into: "Nord".into(),
            name: "IT".into(),
            keep: true,
            ..Default::default()
        };
        assert_eq!(moved(&list, f).unwrap(), ["a", "Nord:n1", "Nord/IT:e1", "Nord:n2", "Süd:s1", "b"]);
        // Renamed to a folder that exists: they become one.
        let f = ArrangeForm { folder: "Süd".into(), name: "nord".into(), keep: true, ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["a", "Nord:n1", "Nord/EDV:e1", "Nord:n2", "Nord:s1", "b"]);
        // A new folder starts at the end of the one it is in.
        let f = ArrangeForm { ids: vec!["a".into(), "b".into()], into: "Nord/Neu".into(), ..Default::default() };
        assert_eq!(
            moved(&list, f).unwrap(),
            ["Nord:n1", "Nord/EDV:e1", "Nord:n2", "Nord/Neu:a", "Nord/Neu:b", "Süd:s1"]
        );
    }

    #[test]
    fn moves_that_cannot_be_are_refused() {
        let list = tree(&[("a", ""), ("e1", "A/B/C"), ("s1", "S")]);
        let refused = |f| moved(&list, f).unwrap_err();
        let en = crate::i18n::en;
        assert_eq!(
            refused(ArrangeForm { folder: "A".into(), into: "A/B".into(), ..Default::default() }),
            en("err_folder_into_itself")
        );
        assert_eq!(
            refused(ArrangeForm { folder: "A".into(), into: "A".into(), ..Default::default() }),
            en("err_folder_into_itself")
        );
        assert_eq!(
            refused(ArrangeForm { folder: "A".into(), into: "S".into(), ..Default::default() }),
            en("err_folder_depth")
        );
        assert_eq!(
            refused(ArrangeForm { ids: vec!["a".into()], into: "1/2/3/4".into(), ..Default::default() }),
            en("err_folder_depth")
        );
        assert_eq!(
            refused(ArrangeForm { folder: "S".into(), name: "x/y".into(), keep: true, ..Default::default() }),
            en("err_folder_name")
        );
        assert_eq!(refused(ArrangeForm { ids: vec!["nope".into()], ..Default::default() }), en("err_not_found"));
        assert_eq!(refused(ArrangeForm { folder: "Nope".into(), ..Default::default() }), en("err_not_found"));
        assert_eq!(
            refused(ArrangeForm { ids: vec!["a".into()], before: "nope".into(), ..Default::default() }),
            en("err_not_found")
        );
    }

    #[test]
    fn in_front_of_itself_is_the_place_it_leaves() {
        let list = tree(&[("a", ""), ("n1", "Nord"), ("e1", "Nord/EDV"), ("n2", "Nord"), ("b", "")]);
        // The first rule of a folder dropped onto the upper half of that folder: out, in front of it.
        let f = ArrangeForm { ids: vec!["n1".into()], before: "n1".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["a", "n1", "Nord/EDV:e1", "Nord:n2", "b"]);
        // The same for a sub-folder that comes first in its folder.
        let list = tree(&[("x", "A/S"), ("y", "A"), ("z", "")]);
        let f = ArrangeForm { folder: "A/S".into(), before: "x".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["S:x", "A:y", "z"]);
        // In front of itself, and nothing after it stays: the end.
        let f = ArrangeForm { ids: vec!["z".into()], before: "z".into(), ..Default::default() };
        assert_eq!(moved(&list, f).unwrap(), ["A/S:x", "A:y", "z"]);
    }

    #[test]
    fn a_sync_keeps_the_folder_a_file_does_not_name() {
        let file =
            json!({"rules": [{"pattern": "a"}, {"pattern": "b", "folder": ""}, {"pattern": "c", "folder": "X"}]});
        let folder = |v: &Value| as_given(v).iter().map(|r| r.get("folder").is_some()).collect::<Vec<_>>();
        assert_eq!(folder(&file), [false, true, true]);
        assert_eq!(folder(&json!([{"folder": "X"}])), [true]);
        assert!(folder(&json!("nope")).is_empty());
    }

    #[test]
    fn monitoring_rules_switched_off_are_skipped() {
        let on = Rule { id: "1".into(), pattern: "*".into(), title: "t".into(), ..Default::default() };
        assert!(on.enabled, "on unless switched off");
        let parsed: Rule = serde_json::from_value(json!({"pattern": "x", "title": "t"})).unwrap();
        assert!(parsed.enabled, "files before 0.12 have no enabled: on");
        let off = Rule { enabled: false, ..on.clone() };
        let wide = Rule { id: "2".into(), pattern: "a*".into(), ..on.clone() };
        let e = crate::hooks::Event {
            key: "k".into(),
            problem: true,
            title: String::new(),
            message: String::new(),
            severity: String::new(),
            host: "abc".into(),
            service: "s".into(),
        };
        assert_eq!(crate::hooks::find_rule_at(&[off.clone(), wide.clone()], "", &e).map(|f| f.0), Some(1));
        // Switched off, it takes no rule's place, and none is said never to apply.
        assert!(crate::shadow::monitoring(&[off.clone(), wide.clone()]).is_empty());
        assert_eq!(crate::shadow::monitoring(&[on, wide.clone()]).len(), 1);
        assert!(crate::shadow::monitoring(&[
            Rule { pattern: "*".into(), ..wide.clone() },
            Rule { enabled: false, ..wide }
        ])
        .is_empty());
    }

    #[test]
    fn tags_are_tidied_and_checked() {
        let tags = |list: &[&str]| clean_tags(&list.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        assert_eq!(
            tags(&[" Standort-Nord ", "", "standort-nord", "import_2026.12"]).unwrap(),
            ["standort-nord", "import_2026.12"]
        );
        assert_eq!(tags(&["mit leerzeichen"]).unwrap_err().1, crate::i18n::en("err_rule_tag"));
        assert_eq!(tags(&["ä"]).unwrap_err().1, crate::i18n::en("err_rule_tag"));
        assert_eq!(tags(&[&"x".repeat(41)]).unwrap_err().1, crate::i18n::en("err_rule_tag"));
        let many: Vec<String> = (0..=MAX_TAGS).map(|n| format!("t{n}")).collect();
        assert_eq!(clean_tags(&many).unwrap_err().1, crate::i18n::en("err_rule_tags_max"));
    }

    #[test]
    fn sync_compares_fields_keys_and_lists() {
        let old = Rule { id: "1".into(), pattern: "Mail*".into(), title: "Mail".into(), ..Default::default() };
        let mut new = Rule { id: "other".into(), ..old.clone() };
        assert!(changed_fields(&old, &new).is_empty(), "the id does not count");
        new.title = "Mail is down".into();
        let fields = changed_fields(&old, &new);
        assert_eq!(fields.len(), 1);
        assert_eq!(
            (fields[0].field.as_str(), &fields[0].old, &fields[0].new),
            ("title", &json!("Mail"), &json!("Mail is down"))
        );
        assert_eq!(Monitoring::key(&old), "mail*\n", "pattern and source, here all of them");
        assert_eq!(Alarm::key(&AlarmRule { name: " Empfang ".into(), ..Default::default() }), "empfang");
        // The fingerprint follows the content of the list.
        assert_eq!(fingerprint(std::slice::from_ref(&old)), fingerprint(std::slice::from_ref(&old)));
        assert_ne!(fingerprint(std::slice::from_ref(&old)), fingerprint(std::slice::from_ref(&new)));
        let tags: Vec<String> = ["kritis", "import-2026-12-15", "ci"].map(String::from).into();
        assert_eq!(import_tags(&tags, Some("ci")).collect::<Vec<_>>(), ["import-2026-12-15", "ci"]);
        assert_eq!(import_tags(&tags, None).collect::<Vec<_>>(), ["import-2026-12-15"]);
    }

    #[test]
    fn files_are_read_with_or_without_the_envelope() {
        let rule = json!({"name": "A", "sources": ["host:*"]});
        let bare = read_file::<Alarm>(&json!([rule])).unwrap();
        assert_eq!(bare[0].as_ref().unwrap().name, "A");
        let full = json!({"format": "notiflag-alarm-rules", "version": 1, "rules": [rule, {"name": 5}]});
        let read = read_file::<Alarm>(&full).unwrap();
        assert!(read[0].is_ok() && read[1].is_err(), "a broken rule is reported on its own");
        let other = json!({"format": "notiflag-monitoring-rules", "rules": []});
        assert_eq!(read_file::<Alarm>(&other).unwrap_err(), crate::i18n::en("err_import_is_monitoring"));
        let alarm = json!({"format": "notiflag-alarm-rules", "rules": []});
        assert_eq!(read_file::<Monitoring>(&alarm).unwrap_err(), crate::i18n::en("err_import_is_alarm"));
        let strange = json!({"format": "something-else", "rules": []});
        assert_eq!(read_file::<Alarm>(&strange).unwrap_err(), crate::i18n::en("err_import_format"));
        let newer = json!({"format": "notiflag-alarm-rules", "version": 99, "rules": []});
        assert_eq!(read_file::<Alarm>(&newer).unwrap_err(), crate::i18n::en("err_import_version"));
        assert_eq!(read_file::<Monitoring>(&json!({"x": 1})).unwrap_err(), crate::i18n::en("err_import_rules"));
        assert_eq!(read_file::<Monitoring>(&json!("text")).unwrap_err(), crate::i18n::en("err_import_rules"));
    }

    #[test]
    fn lists_get_unique_ids_and_names() {
        let rule = |id: &str, name: &str| AlarmRule { id: id.into(), name: name.into(), ..Default::default() };
        let mut rules = vec![rule("a", "One"), rule("a", "Two"), rule("", "one")];
        let errors = tidy_list::<Alarm>(&mut rules);
        assert_eq!(errors.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [2]);
        assert_eq!(rules[0].id, "a");
        assert!(rules[1].id != "a" && !rules[2].id.is_empty() && rules[1].id != rules[2].id);
        let mut monitoring = vec![Rule { pattern: "x".into(), ..Default::default() }; 2];
        assert!(tidy_list::<Monitoring>(&mut monitoring).is_empty(), "patterns may repeat");
    }

    #[test]
    fn pattern_and_source_tell_rules_apart_and_files_name_the_source() {
        let own = Rule { pattern: "Mail*".into(), source: "a".into(), ..Default::default() };
        let all = Rule { pattern: "mail*".into(), ..Default::default() };
        assert_ne!(Monitoring::key(&own), Monitoring::key(&all));
        assert_eq!(Monitoring::key(&own), Monitoring::key(&Rule { pattern: "mail* ".into(), ..own.clone() }));
        let i = |id: &str, name: &str| store::Integration {
            id: id.into(),
            name: name.into(),
            unmatched: "draft".into(),
            delay_seconds: 0,
            targets: vec![],
            created_at: 0,
            last_seen: None,
            events: 0,
        };
        let known = [i("a", "Zabbix"), i("b", "PRTG"), i("c", "prtg")];
        assert_eq!(source_id("zabbix", &known).as_deref(), Ok("a"));
        assert_eq!(source_id("b", &known).as_deref(), Ok("b"), "a list from the API holds ids");
        assert_eq!(source_id("PRTG", &known), Err("err_rule_source_twice"));
        assert_eq!(source_id("Nagios", &known), Err("err_rule_source"));
    }

    #[test]
    fn versions_count_per_kind_and_fields_left_out_stay() {
        let file = |format: &str, version: u64| json!({"format": format, "version": version, "rules": []});
        assert!(read_file::<Monitoring>(&file("notiflag-monitoring-rules", 1)).is_ok());
        assert!(read_file::<Monitoring>(&file("notiflag-monitoring-rules", 2)).is_ok());
        assert!(read_file::<Monitoring>(&file("notiflag-monitoring-rules", 3)).is_err());
        assert!(read_file::<Alarm>(&file("notiflag-alarm-rules", 2)).is_err(), "the other kind stays at 1");
        let old = Rule { name: "Mail".into(), source: "a".into(), ..Default::default() };
        // Read the way a request is: the fields written, and the rule made of them.
        let read = |v: Value| serde_json::from_value::<Sent<Rule>>(v).unwrap();
        let Sent { given, rule: mut sent } = read(json!({"pattern": "x", "enabled": false, "tags": ["a"]}));
        assert_eq!((sent.pattern.as_str(), sent.enabled, sent.tags.len()), ("x", false, 1));
        Monitoring::keep_unnamed(&old, &given, &mut sent);
        assert_eq!((sent.name.as_str(), sent.source.as_str()), ("Mail", "a"), "an older script widens nothing");
        let Sent { given, rule: mut sent } = read(json!({"name": "", "source": ""}));
        Monitoring::keep_unnamed(&old, &given, &mut sent);
        assert_eq!((sent.name.as_str(), sent.source.as_str()), ("", ""));
    }

    #[test]
    fn monitoring_rules_are_tidied() {
        let mut r = Rule {
            pattern: " mail*/smtp ".into(),
            title: "Mail".into(),
            severity: "WARNING".into(),
            tags: vec!["Mail".into()],
            ..Default::default()
        };
        tidy_monitoring(&mut r).unwrap();
        assert_eq!(
            (r.pattern.as_str(), r.severity.as_str(), r.tags.as_slice()),
            ("mail*/smtp", "warning", &["mail".to_string()][..])
        );
        let mut empty = Rule { pattern: "x".into(), ..Default::default() };
        assert_eq!(tidy_monitoring(&mut empty).unwrap_err().1, crate::i18n::en("err_rule"));
        let mut bad_severity =
            Rule { pattern: "x".into(), title: "t".into(), severity: "huge".into(), ..Default::default() };
        assert!(tidy_monitoring(&mut bad_severity).is_err());
    }

    #[test]
    fn the_export_date_is_a_utc_timestamp() {
        let now = timestamp();
        assert_eq!(now.len(), 20);
        assert!(now.starts_with("20") && now.ends_with('Z') && &now[10..11] == "T");
    }
}

/// Timing with the largest lists: `cargo test --release -- --ignored --nocapture timing`.
#[cfg(test)]
mod timing {
    use super::MAX_RULES;
    use crate::store::{AlarmRule, Rule, Team};
    use crate::Desk;
    use std::time::Instant;

    #[test]
    #[ignore]
    fn timing_with_the_largest_lists() {
        // Worst case: no rule fits, so every rule is tried.
        let monitoring: Vec<Rule> = (0..MAX_RULES)
            .map(|n| Rule { pattern: format!("srv-{n:05}-*/svc*"), title: "t".into(), ..Default::default() })
            .collect();
        let event =
            crate::hooks::parse(&serde_json::json!({"status": "down", "host": "unknown-host", "service": "SMTP"}))
                .remove(0);
        let start = Instant::now();
        for _ in 0..100 {
            assert!(crate::hooks::find_rule(&monitoring, &event).is_none());
        }
        println!("monitoring event against {MAX_RULES} rules: {:?}", start.elapsed() / 100);

        let teams: Vec<Team> = (0..200)
            .map(|n| Team {
                id: n.to_string(),
                name: format!("Group {n}"),
                targets: vec![format!("host:PC-{n}-*")],
                shared: false,
            })
            .collect();
        let alarm: Vec<AlarmRule> = (0..MAX_RULES)
            .map(|n| AlarmRule {
                name: format!("R{n}"),
                enabled: true,
                sources: vec![format!("host:PC-{n:05}-*"), format!("team:Group {}", n % 200), format!("user:u{n}")],
                ..Default::default()
            })
            .collect();
        let desk = Desk { user: "anna", computer: "TS-NONE", ..Desk::default() };
        let start = Instant::now();
        for _ in 0..100 {
            assert!(crate::alarm::pick_rule(&alarm, &desk, &teams).is_none());
        }
        println!("silent alarm against {MAX_RULES} rules: {:?}", start.elapsed() / 100);

        // Rules that never apply (A6): every pair is compared when nothing is covered.
        let start = Instant::now();
        assert!(crate::shadow::monitoring(&monitoring).is_empty());
        println!("never applies, {MAX_RULES} monitoring rules with a literal start: {:?}", start.elapsed());
        let wild: Vec<Rule> = (0..MAX_RULES)
            .map(|n| Rule { pattern: format!("*srv-{n:05}*/svc*"), title: "t".into(), ..Default::default() })
            .collect();
        let start = Instant::now();
        assert!(crate::shadow::monitoring(&wild).is_empty());
        println!("never applies, {MAX_RULES} monitoring rules starting with *: {:?}", start.elapsed());
        let start = Instant::now();
        assert!(crate::shadow::alarm(&alarm, &teams).is_empty());
        println!("never applies, {MAX_RULES} silent alarm rules: {:?}", start.elapsed());
    }
}
