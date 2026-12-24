//! The overview of the computers: what each one does, who works on it, the groups they belong to and
//! what they see right now. A terminal server is one computer with several users; groups and
//! messages are a matter of each user.

use crate::reach::{Hits, Online};
use crate::store::{self, now, Computer, DeskSession, Incident, Team};
use crate::{admin, alarm, entra, i18n, internal, msi_version, uplink, Api, App, Desk, HttpError, VERSION};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Groups worth grouping by: AD groups and OUs, Entra groups and notification groups used as
/// recipients somewhere. No new sources: what the server knows anyway.
fn groups_in_use(app: &App) -> Result<Vec<String>, HttpError> {
    let mut groups: Vec<String> = entra::recipients_in_use(app)
        .map_err(internal)?
        .into_iter()
        .filter(|t| matches!(t.split_once(':').map(|(k, _)| k), Some("group" | "ou" | "entra-group" | "team")))
        .collect();
    groups.sort();
    groups.dedup();
    Ok(groups)
}

/// The users that count for these computers: those connected, otherwise the last one.
fn people(list: &[Computer], connected: Vec<DeskSession>) -> Online {
    let there: HashSet<String> = connected.iter().map(|s| s.computer.clone()).collect();
    let mut all = connected;
    all.extend(list.iter().filter(|c| !there.contains(&c.computer)).map(|c| DeskSession {
        computer: c.computer.clone(),
        user: store::short_user(&c.user),
        entra_oid: c.entra_oid.clone(),
    }));
    Online::of(all)
}

/// Which of these groups each computer belongs to, and through how many of its users.
fn grouped(groups: &[String], desks: &[Desk], teams: &[Team]) -> HashMap<String, Vec<(String, usize)>> {
    let mut hits = Hits::new(desks);
    let mut out: HashMap<String, Vec<(String, usize)>> = HashMap::new();
    for group in groups {
        let mut members: HashSet<usize> = HashSet::new();
        for target in crate::plain_targets(std::slice::from_ref(group), teams) {
            members.extend(hits.at(target));
        }
        let mut users: HashMap<&str, usize> = HashMap::new();
        for n in members {
            *users.entry(desks[n].computer).or_default() += 1;
        }
        for (computer, n) in users {
            out.entry(computer.to_string()).or_default().push((group.clone(), n));
        }
    }
    out
}

/// The groups of these computers, for grouping a list. Thousands of computers against hundreds of
/// groups: not on a thread that answers the desktops.
pub(crate) fn groups_of(app: &App, list: &[Computer]) -> Result<HashMap<String, Vec<(String, usize)>>, HttpError> {
    let groups = groups_in_use(app)?;
    let connected = { connected(&app.db.lock().unwrap()) }.map_err(internal)?;
    let people = people(list, connected);
    let teams = app.teams.read().unwrap().clone();
    let dir = app.directory.read().unwrap();
    let snapshot = app.entra.read().unwrap();
    Ok(grouped(&groups, &people.desks(&dir, &snapshot), &teams))
}

fn connected(db: &Connection) -> store::DbResult<Vec<DeskSession>> {
    store::sessions(db, now() - alarm::ONLINE_SECONDS)
}

#[derive(Deserialize)]
pub struct ListQuery {
    groups: Option<String>,
}

/// GET /api/admin/computers: every computer of the last 30 days. `users` names who is connected
/// where several may be; `?groups=1` adds the groups, each with the number of its users there.
pub async fn list(State(app): State<App>, headers: HeaderMap, Query(q): Query<ListQuery>) -> Api {
    admin(&app, &headers)?;
    let with_groups = q.groups.as_deref() == Some("1");
    let answer = tokio::task::spawn_blocking(move || {
        let t = now();
        let (list, connected) = {
            let db = app.db.lock().unwrap();
            (store::computers(&db, t - uplink::ACTIVE_WINDOW).map_err(internal)?, connected(&db).map_err(internal)?)
        };
        let mut users: HashMap<String, Vec<String>> = HashMap::new();
        for s in connected.into_iter().filter(|s| !s.user.is_empty()) {
            users.entry(s.computer).or_default().push(s.user);
        }
        let groups = if with_groups { Some(groups_of(&app, &list)?) } else { None };
        let computers: Vec<Value> = list
            .iter()
            .map(|c| {
                let mut v = json!(c);
                let users = users.remove(&c.computer).unwrap_or_default();
                if c.terminal || users.len() > 1 {
                    v["users"] = json!(users);
                }
                if let Some(groups) = &groups {
                    let mine = groups.get(&c.computer).into_iter().flatten();
                    v["groups"] = mine.map(|(target, users)| json!({"target": target, "users": users})).collect();
                }
                v
            })
            .collect();
        Ok::<_, HttpError>(json!({
            "computers": computers, "now": t, "server_version": VERSION, "msi_version": msi_version(&app),
            "entra_min_version": app.cfg.entra.as_ref().map(|_| entra::CLIENT_MIN),
        }))
    });
    Ok(Json(answer.await.map_err(internal)??))
}

/// What this desk is shown right now, as the desktop itself gets it.
pub(crate) fn shown_to<'a>(live: &'a [Incident], desk: &Desk, teams: &[Team]) -> Vec<&'a Incident> {
    live.iter()
        .filter(|i| crate::visible_with(i, desk, teams) && !alarm::hidden_for(i, desk.user, desk.computer))
        .collect()
}

/// GET /api/admin/computers/{name}: one computer with its users, their groups and what each one
/// sees. Without anyone connected it is the last user, who sees nothing (as far as is known).
pub async fn one(State(app): State<App>, headers: HeaderMap, Path(name): Path<String>) -> Api {
    admin(&app, &headers)?;
    let name = name.trim().to_lowercase();
    let t = now();
    let (computer, here) = {
        let db = app.db.lock().unwrap();
        let computer = store::computer(&db, &name, t - uplink::ACTIVE_WINDOW).map_err(internal)?;
        let mut here = connected(&db).map_err(internal)?;
        here.retain(|s| s.computer == name);
        (computer.ok_or((StatusCode::NOT_FOUND, i18n::en("err_not_found")))?, here)
    };
    let connected = !here.is_empty();
    let people = people(std::slice::from_ref(&computer), here);
    let groups = groups_in_use(&app)?;
    // Both at once, as for the desktops: a group that just got another name.
    let (live, teams) = {
        let live = app.live.read().unwrap();
        (live.clone(), app.teams.read().unwrap().clone())
    };
    let dir = app.directory.read().unwrap();
    let snapshot = app.entra.read().unwrap();
    let users: Vec<Value> = people
        .desks(&dir, &snapshot)
        .iter()
        .map(|desk| {
            let mine: Vec<&String> =
                groups.iter().filter(|g| crate::matches_any(std::slice::from_ref(*g), desk, &teams)).collect();
            let shows: Vec<Value> = if connected { shown_to(&live, desk, &teams) } else { Vec::new() }
                .into_iter()
                .map(|i| json!({"id": i.id, "title": i.title, "severity": i.severity, "status": i.status}))
                .collect();
            json!({"user": desk.user, "entra": desk.entra.is_some(), "groups": mine, "shows": shows})
        })
        .collect();
    let mut v = json!(computer);
    v["now"] = json!(t);
    v["connected"] = json!(connected);
    v["users"] = json!(users);
    Ok(Json(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ad;

    fn at(computer: &str, user: &str) -> DeskSession {
        DeskSession { computer: computer.into(), user: user.into(), entra_oid: String::new() }
    }
    fn pc(computer: &str, user: &str) -> Computer {
        Computer {
            computer: computer.into(),
            user: user.into(),
            version: String::new(),
            last_seen: 1,
            entra: false,
            entra_oid: String::new(),
            signed_off_at: 0,
            off_reason: String::new(),
            first_seen: 0,
            terminal: false,
        }
    }
    fn team(name: &str, targets: &[&str]) -> Team {
        let targets = targets.iter().map(|t| t.to_string()).collect();
        Team { id: name.into(), name: name.into(), targets, shared: false }
    }

    #[test]
    fn groups_go_by_user_and_the_last_one_counts_when_nobody_is_there() {
        let mut dir = ad::Directory::default();
        for (user, group) in [("anna", "cn=a"), ("ben", "cn=b"), ("cem", "cn=a")] {
            let person = ad::Person { groups: [group.to_string()].into_iter().collect(), ..Default::default() };
            dir.users.insert(user.into(), person);
        }
        let teams = [team("Sales", &["group:CN=A", "host:TS*"]), team("Empty", &[])];
        let groups = ["group:CN=a", "group:CN=b", "team:Empty", "team:Gone", "team:Sales"].map(String::from);
        // pc-1 is off; its last user was Cem. On ts01 the last user on record is one of three.
        let list = [pc("ts01", "CORP\\ben"), pc("pc-1", "CORP\\Cem"), pc("pc-2", "dora")];
        let there = vec![at("ts01", "anna"), at("ts01", "ben"), at("ts01", "eve"), at("pc-2", "dora")];
        let snapshot = entra::Snapshot::default();
        let people = people(&list, there);
        let got = grouped(&groups, &people.desks(&dir, &snapshot), &teams);
        let of = |c: &str| got.get(c).cloned().unwrap_or_default();
        let named = |l: &[(&str, usize)]| l.iter().map(|(g, n)| (g.to_string(), *n)).collect::<Vec<_>>();
        assert_eq!(of("ts01"), named(&[("group:CN=a", 1), ("group:CN=b", 1), ("team:Sales", 3)]));
        assert_eq!(of("pc-1"), named(&[("group:CN=a", 1), ("team:Sales", 1)]));
        // An empty or a deleted group has nobody in it, never everyone.
        assert!(of("pc-2").is_empty());
    }

    #[test]
    fn two_users_of_one_terminal_server_see_different_things() {
        let message = |id: &str, targets: &[&str]| {
            let mut i = store::tests::message(id, "active", "manual");
            i.targets = targets.iter().map(|t| t.to_string()).collect();
            i
        };
        let mut dir = ad::Directory::default();
        dir.users.insert("anna".into(), Default::default());
        dir.users.insert("ben".into(), Default::default());
        let mut raised = message("alarm", &[]);
        raised.source = alarm::SOURCE.into();
        raised.ext_key = Some("ts01/ben".into());
        raised.alarm = Some(store::AlarmState { shared_host: true, ..Default::default() });
        let live = [message("all", &[]), message("anna", &["user:anna"]), message("gone", &["team:Gone"]), raised];
        let online = Online::of(vec![at("ts01", "anna"), at("ts01", "ben")]);
        let snapshot = entra::Snapshot::default();
        let seen: Vec<Vec<&str>> = online
            .desks(&dir, &snapshot)
            .iter()
            .map(|d| shown_to(&live, d, &[]).iter().map(|i| i.id.as_str()).collect())
            .collect();
        // Who raised a silent alarm does not see it, and the overview says so.
        assert_eq!(seen, [vec!["all", "anna", "alarm"], vec!["all"]]);
    }
}
