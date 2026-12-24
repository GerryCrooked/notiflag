//! Recipients with a star: they stand as tiles above the search when a message is written. Kept on
//! this server, the same for every admin. A star is only a shortcut, it never sends to anybody.

use crate::store::{self, Team};
use crate::{ad, admin, bad, check_targets, entra, i18n, internal, Api, App, HttpError};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;

/// "Everyone" has a tile of its own and does not count.
pub const MAX: usize = 8;
const KINDS: [&str; 4] = ["team", "group", "ou", "entra-group"];

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Whether this recipient still exists, as far as this server can tell. Not knowing is no "no".
fn found(target: &str, teams: &[Team], ad: Option<&ad::Directory>, entra_gone: Option<&HashSet<String>>) -> bool {
    let Some((kind, value)) = target.split_once(':') else { return false };
    let known = |list: &[String]| list.iter().any(|x| same(x, value));
    match kind {
        "team" => teams.iter().any(|t| t.name.eq_ignore_ascii_case(value)),
        "group" | "ou" => {
            ad.is_some_and(|d| d.last_sync.is_none() || known(if kind == "group" { &d.groups } else { &d.ous }))
        }
        "user" => ad.is_some_and(|d| d.last_sync.is_none() || d.users.contains_key(&value.trim().to_lowercase())),
        "entra-group" | "entra-user" => entra_gone.is_some_and(|gone| !gone.contains(target)),
        // A computer may be switched off, and a pattern may fit one that is still to come.
        "host" => true,
        _ => false,
    }
}

/// Each of these recipients, with whether it still exists.
fn look_up(app: &App, db: &Connection, targets: Vec<String>) -> Result<Vec<(String, bool)>, HttpError> {
    let gone = app.cfg.entra.as_ref().map(|_| entra::gone(db)).transpose().map_err(internal)?;
    let teams = app.teams.read().unwrap();
    let dir = app.directory.read().unwrap();
    let ad = app.cfg.ad.as_ref().map(|_| &*dir);
    // Recipients of an add-on: it knows whether they exist.
    let foreign = |t: &str| {
        t.split_once(':').is_some_and(|(kind, _)| app.ext.as_ref().is_some_and(|e| e.target_kinds.contains(&kind)))
    };
    Ok(targets
        .into_iter()
        .map(|t| {
            let there = foreign(&t) || found(&t, &teams, ad, gone.as_ref());
            (t, there)
        })
        .collect())
}

/// The favourites in their order, with whether each still exists.
pub fn list(app: &App, db: &Connection) -> Result<Value, HttpError> {
    let all = look_up(app, db, store::favourites(db).map_err(internal)?)?;
    Ok(all.into_iter().map(|(target, found)| json!({"target": target, "found": found})).collect())
}

#[derive(Deserialize)]
pub struct Recipients {
    targets: Vec<String>,
}

/// POST /api/admin/targets/check: which of these recipients no longer exist. Asked before a template
/// or a message that is over fills in the form.
pub async fn check(State(app): State<App>, headers: HeaderMap, Json(q): Json<Recipients>) -> Api {
    admin(&app, &headers)?;
    if q.targets.len() > crate::MAX_TARGETS {
        return Err(bad("err_targets_max"));
    }
    let db = app.db.lock().unwrap();
    let gone = look_up(&app, &db, q.targets)?.into_iter().filter(|(_, found)| !found).map(|(t, _)| t);
    Ok(Json(json!({"gone": gone.collect::<Vec<_>>()})))
}

fn answer(app: &App, db: &Connection) -> Api {
    Ok(Json(json!({"favourites": list(app, db)?, "max": MAX})))
}

pub async fn get(State(app): State<App>, headers: HeaderMap) -> Api {
    admin(&app, &headers)?;
    let db = app.db.lock().unwrap();
    answer(&app, &db)
}

/// One change to one favourite, so that two admins do not undo each other.
#[derive(Deserialize)]
pub struct Change {
    target: String,
    /// Give or take the star.
    star: Option<bool>,
    /// Places to move it: negative to the front.
    #[serde(default, rename = "move")]
    by: i64,
}

#[derive(Debug, PartialEq)]
enum Refused {
    Full,
}

fn apply(all: &mut Vec<String>, target: &str, star: Option<bool>, by: i64) -> Result<(), Refused> {
    let mut at = all.iter().position(|t| same(t, target));
    match (star, at) {
        (Some(true), None) if all.len() >= MAX => return Err(Refused::Full),
        (Some(true), None) => {
            all.push(target.into());
            at = Some(all.len() - 1);
        }
        (Some(false), Some(n)) => {
            all.remove(n);
            at = None;
        }
        _ => {}
    }
    if let Some(n) = at.filter(|_| by != 0) {
        let to = (n as i64).saturating_add(by).clamp(0, all.len() as i64 - 1) as usize;
        let moved = all.remove(n);
        all.insert(to, moved);
    }
    Ok(())
}

/// POST /api/admin/favourites `{"target","star"}` or `{"target","move"}`; answers with the list.
pub async fn change(State(app): State<App>, headers: HeaderMap, Json(c): Json<Change>) -> Api {
    admin(&app, &headers)?;
    let mut target = c.target.trim().to_string();
    if c.star == Some(true) {
        if !target.split_once(':').is_some_and(|(kind, _)| KINDS.contains(&kind)) {
            return Err(bad("err_favourite_kind"));
        }
        // Also has the members of an Entra ID group read, so that it can be counted.
        target = check_targets(&app, &[target])?.remove(0);
    }
    let db = app.db.lock().unwrap();
    let mut all = store::favourites(&db).map_err(internal)?;
    apply(&mut all, &target, c.star, c.by)
        .map_err(|Refused::Full| (StatusCode::CONFLICT, i18n::en("err_favourites_max")))?;
    store::set_favourites(&db, &all).map_err(internal)?;
    answer(&app, &db)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_stars_in_an_order_of_ones_own() {
        let mut all = Vec::new();
        for n in 0..MAX {
            apply(&mut all, &format!("team:T{n}"), Some(true), 0).unwrap();
        }
        assert_eq!(apply(&mut all, "team:T9", Some(true), 0), Err(Refused::Full));
        // One that has its star already is no ninth one.
        apply(&mut all, "TEAM:t3", Some(true), 0).unwrap();
        assert_eq!(all.len(), MAX);
        apply(&mut all, "team:T3", None, -1).unwrap();
        apply(&mut all, "team:T0", None, -5).unwrap();
        apply(&mut all, "team:T1", None, 100).unwrap();
        assert_eq!(all[..3], ["team:T0", "team:T3", "team:T2"]);
        assert_eq!(all[MAX - 1], "team:T1");
        apply(&mut all, "team:T3", Some(false), 0).unwrap();
        // Gone meanwhile: nothing to move and nothing to take.
        apply(&mut all, "team:T3", None, 1).unwrap();
        apply(&mut all, "team:T3", Some(false), 0).unwrap();
        assert_eq!(all.len(), MAX - 1);
    }

    #[test]
    fn what_no_longer_exists_is_marked_but_not_what_is_only_unknown() {
        let team = Team { id: "1".into(), name: "Finance".into(), targets: vec![], shared: false };
        let teams = std::slice::from_ref(&team);
        let mut dir =
            ad::Directory { groups: vec!["CN=A,DC=x".into()], ous: vec!["OU=B,DC=x".into()], ..Default::default() };
        assert!(found("team:finance", teams, None, None) && !found("team:HR", teams, None, None));
        // Not read yet: nothing is called missing.
        assert!(found("group:CN=gone,DC=x", teams, Some(&dir), None));
        dir.last_sync = Some(1);
        assert!(!found("group:CN=gone,DC=x", teams, Some(&dir), None));
        assert!(found("group:cn=a,dc=X", teams, Some(&dir), None) && found("ou:OU=B,DC=x", teams, Some(&dir), None));
        assert!(!found("ou:CN=A,DC=x", teams, Some(&dir), None));
        dir.users.insert("anna".into(), Default::default());
        assert!(found("user:Anna", teams, Some(&dir), None) && !found("user:ben", teams, Some(&dir), None));
        assert!(found("host:PC-*", teams, None, None) && !found("user:anna", teams, None, None));
        // Without the directory or Entra ID nobody could be reached through them.
        assert!(!found("group:CN=A,DC=x", teams, None, None) && !found("entra-group:1", teams, None, None));
        let gone = HashSet::from(["entra-group:2".to_string()]);
        assert!(found("entra-group:1", teams, None, Some(&gone)) && !found("entra-group:2", teams, None, Some(&gone)));
    }
}
