//! How many desks a message goes to: counted before it is sent, and after it who has been given it.
//! A desk is a user at a computer that is connected right now. A PC counts once, a terminal server
//! once per user signed in.

use crate::store::{self, now, DeskSession, Incident, Team};
use crate::{ad, admin, alarm, bad, entra, internal, Api, App, Desk};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::Json;
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use tracing::warn;

// ---- who is connected -------------------------------------------------------------------------

/// The desks connected right now, with the identity each one proved at its last contact.
pub struct Online(Vec<(DeskSession, Option<entra::Verified>)>);

impl Online {
    pub fn load(db: &Connection) -> store::DbResult<Self> {
        Ok(Self::of(store::sessions(db, now() - alarm::ONLINE_SECONDS)?))
    }

    pub fn of(sessions: Vec<DeskSession>) -> Self {
        let named: HashSet<String> =
            sessions.iter().filter(|s| !s.user.is_empty()).map(|s| s.computer.clone()).collect();
        // A contact without a user next to one with a user is the same desk, not another one.
        let desks = sessions.into_iter().filter(|s| !s.user.is_empty() || !named.contains(&s.computer));
        Self(
            desks
                .map(|s| {
                    let who = (!s.entra_oid.is_empty()).then(|| entra::Verified { oid: s.entra_oid.clone() });
                    (s, who)
                })
                .collect(),
        )
    }

    /// The desks as the recipients are checked against, for a message on screen as for a count.
    pub fn desks<'a>(&'a self, dir: &'a ad::Directory, snapshot: &'a entra::Snapshot) -> Vec<Desk<'a>> {
        let desk = |(s, who): &'a (DeskSession, Option<entra::Verified>)| Desk {
            user: &s.user,
            computer: &s.computer,
            person: dir.users.get(&s.user),
            entra: who.as_ref(),
            snapshot: Some(snapshot),
        };
        self.0.iter().map(desk).collect()
    }
}

// ---- before sending ---------------------------------------------------------------------------

/// What one list of recipients reaches.
#[derive(Debug, PartialEq)]
pub struct Reach {
    /// Desks, none of them counted twice. Without what `unknown` would add.
    pub count: usize,
    /// Recipients whose members this server does not know (yet).
    pub unknown: Vec<String>,
}

/// Which desks a plain recipient is: each one is checked once per desk, however often it is asked for.
pub struct Hits<'a> {
    desks: &'a [Desk<'a>],
    known: HashMap<String, Vec<usize>>,
}

impl<'a> Hits<'a> {
    pub fn new(desks: &'a [Desk<'a>]) -> Self {
        Self { desks, known: HashMap::new() }
    }

    pub fn at(&mut self, target: &str) -> &[usize] {
        let desks = self.desks;
        self.known
            .entry(target.to_string())
            .or_insert_with(|| (0..desks.len()).filter(|n| crate::matches_target(target, &desks[*n])).collect())
    }
}

/// Counts many lists at once. Every plain recipient is checked once per desk, however many lists
/// and groups name it. `unknown` says whether this server cannot tell who a recipient is.
fn count(lists: &[Vec<String>], desks: &[Desk], teams: &[Team], unknown: impl Fn(&str) -> bool) -> Vec<Reach> {
    let mut hits = Hits::new(desks);
    let mut out = Vec::with_capacity(lists.len());
    for list in lists {
        if list.is_empty() {
            // No recipients: everyone, as for a message.
            out.push(Reach { count: desks.len(), unknown: Vec::new() });
            continue;
        }
        let mut reached = vec![false; desks.len()];
        let mut open: Vec<String> = Vec::new();
        for target in crate::plain_targets(list, teams) {
            if unknown(target) {
                if !open.iter().any(|t| t == target) {
                    open.push(target.into());
                }
                continue;
            }
            for n in hits.at(target) {
                reached[*n] = true;
            }
        }
        out.push(Reach { count: reached.iter().filter(|r| **r).count(), unknown: open });
    }
    out
}

#[derive(Deserialize)]
pub struct Question {
    recipients: Vec<Vec<String>>,
}

/// Lists of recipients in one question at most.
const MAX_LISTS: usize = 200;

/// POST /api/admin/reach: how many desks each list of recipients reaches right now.
pub async fn ask(State(app): State<App>, headers: HeaderMap, Json(q): Json<Question>) -> Api {
    admin(&app, &headers)?;
    let long = |t: &String| t.len() > crate::MAX_TARGET_VALUE + 40;
    if q.recipients.len() > MAX_LISTS || q.recipients.iter().any(|l| l.len() > crate::MAX_TARGETS || l.iter().any(long))
    {
        return Err(bad("err_targets_max"));
    }
    // Thousands of desks against hundreds of lists: not on a thread that answers the desktops.
    let answer = tokio::task::spawn_blocking(move || {
        let online = {
            let db = app.db.lock().unwrap();
            // Contacts of the last moments are not stored yet.
            let waiting = crate::take_seen(&db, &app.seen, None);
            store::record_clients(&db, &waiting).and_then(|_| Online::load(&db))
        }
        .map_err(internal)?;
        let teams = app.teams.read().unwrap().clone();
        let dir = app.directory.read().unwrap();
        let snapshot = app.entra.read().unwrap();
        let unknown = |target: &str| match target.split_once(':') {
            // Only groups in use are read from Entra ID.
            Some(("entra-group", id)) => {
                !snapshot.members.contains_key(&format!("entra-group:{}", id.trim().to_ascii_lowercase()))
            }
            // Right after a start the directory is not read yet.
            Some(("group" | "ou" | "user", _)) => app.cfg.ad.is_some() && dir.last_sync.is_none(),
            // Recipients of an add-on: it decides where they go.
            Some((kind, _)) => app.ext.as_ref().is_some_and(|e| e.target_kinds.contains(&kind)),
            None => false,
        };
        let desks = online.desks(&dir, &snapshot);
        let reach: Vec<_> = count(&q.recipients, &desks, &teams, unknown)
            .into_iter()
            .map(|r| json!({"count": r.count, "unknown": r.unknown}))
            .collect();
        Ok::<_, crate::HttpError>(json!({"reach": reach}))
    });
    Ok(Json(answer.await.map_err(internal)??))
}

// ---- after sending ----------------------------------------------------------------------------

type Mark = [u8; 16];

/// Which desks have been given which running message. `known` is what the database has or is about
/// to get, so that a desktop asking again costs nothing.
#[derive(Default)]
pub struct Delivered {
    known: HashMap<String, HashSet<Mark>>,
    waiting: Vec<(String, Mark)>,
}

/// Stands for one desk in one message: the same desk looks different in every message, so what is
/// stored does not tell who read what.
fn mark(incident: &str, computer: &str, user: &str) -> Mark {
    let hash = Sha256::new()
        .chain_update(incident)
        .chain_update([0])
        .chain_update(computer.trim().to_lowercase())
        .chain_update([0])
        .chain_update(store::short_user(user))
        .finalize();
    hash[..16].try_into().expect("16 bytes")
}

impl Delivered {
    pub fn load(db: &Connection) -> store::DbResult<Self> {
        Ok(Self { known: store::delivered(db)?, waiting: Vec::new() })
    }

    /// This desk is being given these messages. Silent alarms do not count: who sees one is their own matter.
    pub fn note<'a>(&mut self, incidents: impl Iterator<Item = &'a Incident>, computer: &str, user: &str) {
        for i in incidents.filter(|i| i.status == "active" && i.alarm.is_none()) {
            let mark = mark(&i.id, computer, user);
            if self.known.entry(i.id.clone()).or_default().insert(mark) {
                self.waiting.push((i.id.clone(), mark));
            }
        }
    }

    /// Stores what is new; a message that is over keeps only its number.
    pub fn flush(&mut self, db: &Connection) -> store::DbResult<()> {
        let running = store::save_delivered(db, &self.waiting)?;
        self.waiting.clear();
        self.known.retain(|id, _| running.contains(id));
        Ok(())
    }
}

/// Runs with the housekeeping and before the numbers are read.
pub fn flush(app: &App, db: &Connection) {
    if let Err(e) = app.delivered.lock().unwrap().flush(db) {
        warn!("storing where messages arrived failed: {e}"); // kept for the next time
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUP: &str = "entra-group:00000000-0000-0000-0000-000000000001";

    fn at(computer: &str, user: &str) -> DeskSession {
        DeskSession { computer: computer.into(), user: user.into(), entra_oid: String::new() }
    }
    fn list(targets: &[&str]) -> Vec<String> {
        targets.iter().map(|t| t.to_string()).collect()
    }
    fn numbers(online: &Online, lists: &[Vec<String>], teams: &[Team], dir: &ad::Directory) -> Vec<usize> {
        let snap = entra::Snapshot::default();
        count(lists, &online.desks(dir, &snap), teams, |_| false).into_iter().map(|r| r.count).collect()
    }

    #[test]
    fn a_pc_counts_once_and_a_terminal_server_once_per_user() {
        let online = Online::of(vec![
            at("pc-1", "anna"),
            at("pc-1", ""),
            at("ts01", "anna"),
            at("ts01", "ben"),
            at("ts01", "cem"),
            at("pc-9", ""),
        ]);
        let lists = [list(&["host:PC-1"]), list(&["host:TS*"]), list(&[]), list(&["host:PC-*", "host:pc-1"])];
        assert_eq!(numbers(&online, &lists, &[], &ad::Directory::default()), [1, 3, 5, 2]);
    }

    #[test]
    fn a_user_in_several_groups_counts_once() {
        let person = |groups: &[&str]| ad::Person {
            dn: "CN=x,OU=Office,DC=example".into(),
            groups: groups.iter().map(|g| g.to_string()).collect(),
            ..Default::default()
        };
        let mut dir = ad::Directory::default();
        dir.users.insert("anna".into(), person(&["cn=a", "cn=b"]));
        dir.users.insert("ben".into(), person(&["cn=b"]));
        let team =
            Team { id: "1".into(), name: "Finance".into(), targets: list(&["group:CN=a", "host:PC-1"]), shared: false };
        let online = Online::of(vec![at("pc-1", "anna"), at("pc-2", "ben"), at("pc-3", "guest")]);
        let lists = [
            list(&["group:CN=a", "group:CN=b", "user:anna", "team:finance"]),
            list(&["team:Finance"]),
            list(&["ou:OU=Office,DC=example"]),
            // A group that does not exist reaches nobody, never everyone.
            list(&["team:Gone"]),
        ];
        assert_eq!(numbers(&online, &lists, &[team], &dir), [2, 1, 2, 0]);
    }

    #[test]
    fn an_entra_group_not_read_yet_is_named_instead_of_counted() {
        let online = Online::of(vec![at("pc-1", "anna")]);
        let team = Team { id: "1".into(), name: "Sales".into(), targets: list(&[GROUP, "host:PC-1"]), shared: false };
        let snap = entra::Snapshot::default();
        let dir = ad::Directory::default();
        let unknown = |t: &str| t.starts_with("entra-group:");
        let got =
            count(&[list(&["team:Sales", GROUP]), list(&["host:PC-1"])], &online.desks(&dir, &snap), &[team], unknown);
        assert_eq!(got[0], Reach { count: 1, unknown: list(&[GROUP]) });
        assert_eq!(got[1], Reach { count: 1, unknown: vec![] });
    }

    /// 5000 desks and 200 lists that share their recipients: the bound is generous (debug build).
    #[test]
    fn many_desks_and_groups_are_counted_quickly() {
        let online = Online::of((0..5000).map(|n| at(&format!("pc-{n:04}"), &format!("user{n}"))).collect());
        let teams: Vec<Team> = (0..200)
            .map(|n| Team {
                id: n.to_string(),
                name: format!("Team {n}"),
                targets: (0..10).map(|m| format!("host:PC-{:02}*", (n + m) % 50)).collect(),
                shared: false,
            })
            .collect();
        let lists: Vec<_> = (0..200).map(|n| vec![format!("team:Team {n}")]).collect();
        let started = std::time::Instant::now();
        let got = numbers(&online, &lists, &teams, &ad::Directory::default());
        assert!(got.iter().all(|n| *n == 1000), "{got:?}");
        assert!(started.elapsed().as_secs_f32() < 3.0, "{:?}", started.elapsed());
    }

    #[test]
    fn arrivals_survive_a_restart_and_leave_only_the_number() {
        let db = store::open(":memory:").unwrap();
        let mut i = store::tests::message("m1", "active", "manual");
        store::insert_incident(&db, &i).unwrap();
        let mut d = Delivered::load(&db).unwrap();
        for (computer, user) in [("PC-1", "CORP\\Anna"), ("pc-1", "anna"), ("ts01", "anna"), ("ts01", "ben")] {
            d.note([&i].into_iter(), computer, user);
        }
        d.flush(&db).unwrap();
        assert_eq!(store::reached(&db).unwrap()["m1"], 3);
        // Started again: who had it before is not counted twice.
        let mut d = Delivered::load(&db).unwrap();
        d.note([&i].into_iter(), "ts01", "ben");
        d.note([&i].into_iter(), "pc-2", "cem");
        // The end comes before the last one is stored: it still counts.
        store::resolve_incident(&db, "m1", "admin").unwrap();
        d.flush(&db).unwrap();
        assert_eq!(store::reached(&db).unwrap()["m1"], 4);
        let rows: i64 = db.query_row("SELECT COUNT(*) FROM delivered", [], |r| r.get(0)).unwrap();
        assert_eq!((rows, d.known.len()), (0, 0));
        // A desktop still being answered with the old list changes nothing any more.
        d.note([&i].into_iter(), "pc-3", "dora");
        d.flush(&db).unwrap();
        assert_eq!(store::reached(&db).unwrap()["m1"], 4);
        // Silent alarms are left out.
        i.id = "a1".into();
        i.alarm = Some(Default::default());
        store::insert_incident(&db, &i).unwrap();
        d.note([&i].into_iter(), "pc-1", "anna");
        d.flush(&db).unwrap();
        assert!(!store::reached(&db).unwrap().contains_key("a1"));
    }

    #[test]
    fn a_desk_looks_different_in_every_message() {
        assert_eq!(mark("m1", "PC-1", "CORP\\Anna"), mark("m1", "pc-1", "anna"));
        assert_ne!(mark("m1", "pc-1", "anna"), mark("m2", "pc-1", "anna"));
    }
}
