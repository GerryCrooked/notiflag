//! Silent alarm: a user presses a hotkey on a desktop and the server raises a message for
//! everyone or for chosen recipients. The desktop that triggered it shows nothing.
//!
//! Desktops call `POST /api/client/alarm` with the client token; the message is an ordinary
//! incident (source `alarm`, external key `<computer>/<user>`), so targeting, delivery, history
//! and resolving work as for every other message. Abuse and false alarms are damped by the
//! settings (off by default), a per-desktop cooldown, a global limit and by only accepting
//! computers that have connected before.

use crate::store::{self, now, Incident};
use crate::{actor, bad, bearer, check_targets, clean, internal, ok, refresh, same, Api, App, HttpError};
use axum::{
    extract::{Path, State},
    http::HeaderMap,
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::json;
use tracing::{info, warn};

/// Source of alarm messages.
pub const SOURCE: &str = "alarm";
/// At most this many alarms in [`BURST_WINDOW`] seconds, across all desktops.
pub const BURST_LIMIT: i64 = 5;
pub const BURST_WINDOW: i64 = 600;

/// Normalises a hotkey such as `strg+umschalt+ü` to `Ctrl+Shift+Ü`.
///
/// Modifiers: Ctrl (Strg, Control), Alt, Shift (Umschalt), Win, and AltGr (= Ctrl+Alt, as
/// Windows sees it). The key is F1–F24 or one character of the keyboard layout. Plain
/// characters need two modifiers and F-keys one, and at least one modifier must be Ctrl, Alt
/// or Win, so normal typing and shortcuts such as Ctrl+C stay untouched. Ctrl+Alt plus a
/// character alone is refused: that is AltGr, which types @, € and the like on many layouts.
pub fn parse_hotkey(raw: &str) -> Option<String> {
    let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
    let mut key: Option<String> = None;
    for part in raw.split('+').map(str::trim) {
        let lower = part.to_lowercase();
        if lower == "altgr" {
            if ctrl || alt {
                return None;
            }
            (ctrl, alt) = (true, true);
            continue;
        }
        let flag = match lower.as_str() {
            "ctrl" | "strg" | "control" => &mut ctrl,
            "alt" => &mut alt,
            "shift" | "umschalt" => &mut shift,
            "win" | "windows" => &mut win,
            _ => {
                if key.is_some() {
                    return None;
                }
                let mut chars = part.chars();
                key = match (chars.next(), chars.next()) {
                    (Some(c), None) if !c.is_whitespace() && !c.is_control() => Some(c.to_uppercase().collect()),
                    _ => {
                        let n: u8 = lower.strip_prefix('f')?.parse().ok()?;
                        (1..=24).contains(&n).then(|| format!("F{n}"))
                    }
                };
                key.as_ref()?;
                continue;
            }
        };
        if *flag {
            return None;
        }
        *flag = true;
    }
    let key = key?;
    let mods = [ctrl, alt, shift, win].iter().filter(|m| **m).count();
    let function = key.chars().count() > 1;
    if !(ctrl || alt || win) || mods < if function { 1 } else { 2 } {
        return None;
    }
    if !function && ctrl && alt && !shift && !win {
        return None;
    }
    let mut out: Vec<&str> = Vec::new();
    for (on, name) in [(ctrl, "Ctrl"), (alt, "Alt"), (shift, "Shift"), (win, "Win")] {
        if on {
            out.push(name);
        }
    }
    out.push(&key);
    Some(out.join("+"))
}

/// Fills `{user}` and `{computer}` into a configured text.
pub fn fill(template: &str, user: &str, computer: &str) -> String {
    template.replace("{user}", user).replace("{computer}", computer)
}

/// The external key that ties an alarm to the desktop session that raised it.
pub fn origin(user: &str, computer: &str) -> String {
    format!("{}/{}", computer.trim().to_lowercase(), user.rsplit('\\').next().unwrap_or("").trim().to_lowercase())
}

/// An alarm is never shown on the computer that raised it, whoever is signed in there and
/// even when that computer is among the recipients: that is what makes it silent.
pub fn hidden_for(i: &Incident, computer: &str) -> bool {
    let here = format!("{}/", computer.trim().to_lowercase());
    i.source == SOURCE && i.ext_key.as_deref().is_some_and(|key| key.starts_with(&here))
}

#[derive(Deserialize)]
pub struct Trigger {
    #[serde(default)]
    user: String,
    #[serde(default)]
    computer: String,
}

/// What happened to one trigger; also returned to the desktop, which only logs it.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Created(Box<Incident>),
    /// An alarm from this session is still open.
    Open,
    /// Within the cooldown of the previous alarm from this session.
    Cooldown,
    /// Too many alarms on this server in a short time.
    Limited,
}

/// Until when test mode is on (unix time; 0 or past = off). Stored outside the settings so
/// that saving the settings page never switches it on or off by accident.
pub fn test_until(conn: &rusqlite::Connection) -> i64 {
    store::kv_get(conn, "alarm_test_until").ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Title prefix of test alarms.
fn test_prefix(language: &str) -> &'static str {
    if language == "de" {
        "PROBEALARM – "
    } else {
        "TEST ALARM – "
    }
}

/// Decides and, when allowed, stores the alarm; a test alarm while test mode is on.
pub fn raise(conn: &rusqlite::Connection, s: &store::Settings, user: &str, computer: &str) -> store::DbResult<Outcome> {
    raise_as(conn, s, user, computer, false)
}

/// As [`raise`]; `force_test` makes it a test alarm whatever the mode. Settings and checks
/// are taken as arguments so that the rules can be tested without a running server.
///
/// A real alarm is never held up by a test: an open test alarm from the same desktop is
/// resolved, and neither the cooldown nor the burst limit count tests.
pub fn raise_as(
    conn: &rusqlite::Connection,
    s: &store::Settings,
    user: &str,
    computer: &str,
    force_test: bool,
) -> store::DbResult<Outcome> {
    let key = origin(user, computer);
    let t = now();
    let test = force_test || test_until(conn) > t;
    if let Some(last) = store::latest_by_key(conn, SOURCE, &key)? {
        let last_test = last.alarm.as_ref().is_some_and(|a| a.test);
        let open = last.status == "active" || last.status == "draft";
        if open && last_test && !test {
            store::resolve_incident(conn, &last.id, "alarm:real-alarm")?;
        } else if open {
            return Ok(Outcome::Open);
        } else if last.created_at > t - s.alarm_cooldown_seconds && (test || !last_test) {
            return Ok(Outcome::Cooldown);
        }
    }
    let recent = if test {
        store::count_created_since(conn, SOURCE, t - BURST_WINDOW)?
    } else {
        store::count_real_alarms_since(conn, t - BURST_WINDOW)?
    };
    if recent >= BURST_LIMIT {
        return Ok(Outcome::Limited);
    }
    let shown_computer = computer.to_uppercase();
    let prefix = if test { test_prefix(&s.language) } else { "" };
    let incident = Incident {
        id: uuid::Uuid::new_v4().to_string(),
        title: clean(&format!("{prefix}{}", fill(&s.alarm_title, user, &shown_computer)), 120).replace('\n', " "),
        message: clean(&fill(&s.alarm_message, user, &shown_computer), 1500),
        severity: SOURCE.into(),
        targets: s.alarm_targets.clone(),
        status: "active".into(),
        source: SOURCE.into(),
        ext_key: Some(key),
        created_at: t,
        starts_at: t,
        ends_at: (s.alarm_minutes > 0).then(|| t + s.alarm_minutes * 60),
        resolved_at: None,
        created_by: format!("{SOURCE}:{user}@{shown_computer}"),
        approved_by: None,
        resolved_by: None,
        alarm: Some(store::AlarmState { test, ..Default::default() }),
    };
    store::insert_incident(conn, &incident)?;
    Ok(Outcome::Created(Box::new(incident)))
}

/// Settings checks that need the running server (recipients must exist).
pub fn check_settings(app: &App, s: &mut store::Settings) -> Result<(), HttpError> {
    s.alarm_targets = check_targets(app, &s.alarm_targets)?;
    if !["off", "targets", "all"].contains(&s.alarm_fallback.as_str()) {
        return Err(bad("alarm_fallback must be off, targets or all"));
    }
    s.alarm_fallback_targets = check_targets(app, &s.alarm_fallback_targets)?;
    if s.alarm_fallback == "targets" && s.alarm_fallback_targets.is_empty() {
        return Err(bad("Choose the fallback recipients"));
    }
    if s.alarm_escalation.len() > MAX_STEPS {
        return Err(bad("At most 10 escalation steps"));
    }
    for step in &mut s.alarm_escalation {
        if !(1..=1440).contains(&step.minutes) {
            return Err(bad("Escalation steps need 1 to 1440 minutes"));
        }
        step.targets = if step.all { Vec::new() } else { check_targets(app, &step.targets)? };
        if !step.all && step.targets.is_empty() {
            return Err(bad("Choose recipients for every escalation step"));
        }
    }
    s.alarm_escalation.sort_by_key(|step| step.minutes);
    Ok(())
}

/// Escalation steps per alarm.
pub const MAX_STEPS: usize = 10;

/// Recipients widened by `extra`, or to every desktop. An empty list already means everyone.
fn widen(targets: &[String], all: bool, extra: &[String]) -> Vec<String> {
    if targets.is_empty() || all {
        return Vec::new();
    }
    let mut out = targets.to_vec();
    for t in extra {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
            out.push(t.clone());
        }
    }
    out
}

/// Applies the escalation steps that are due for an alarm raised at `created`, unless someone
/// takes care of it already. Returns the new recipients and state when a step was applied.
pub fn plan_escalation(
    s: &store::Settings,
    targets: &[String],
    state: &store::AlarmState,
    created: i64,
    t: i64,
) -> Option<(Vec<String>, store::AlarmState)> {
    if state.claimed_by.is_some() {
        return None;
    }
    let mut next_targets = targets.to_vec();
    let mut next = state.clone();
    for (n, step) in s.alarm_escalation.iter().enumerate().skip(state.escalated) {
        if t < created + step.minutes * 60 {
            break;
        }
        next_targets = widen(&next_targets, step.all, &step.targets);
        next.escalated = n + 1;
        next.events.push(store::AlarmEvent { at: t, step: Some(n + 1), kind: "escalated".into() });
    }
    (next.escalated != state.escalated).then_some((next_targets, next))
}

// ---- "I'll take care of it" -------------------------------------------------------------

/// Texts for the desktops around claiming, in the server language. `{user}` is filled in.
pub struct ClaimTexts {
    pub hint: &'static str,
    pub title: &'static str,
    pub question: &'static str,
    pub claimed: &'static str,
    pub clear_hint: &'static str,
    pub clear_question: &'static str,
}

pub fn claim_texts(language: &str) -> ClaimTexts {
    if language == "de" {
        ClaimTexts {
            hint: "Klicken: Ich kümmere mich",
            title: "Stiller Alarm",
            question: "Kümmerst du dich um diesen Alarm?\n\nDie anderen Empfänger sehen dann, dass du dich darum kümmerst. Wer den Alarm ausgelöst hat, sieht davon nichts.",
            claimed: "{user} kümmert sich",
            clear_hint: "Klicken: Entwarnung senden",
            clear_question: "Ist wieder alles in Ordnung?\n\nDie Entwarnung beendet den Alarm für alle.",
        }
    } else {
        ClaimTexts {
            hint: "Click: I'll take care of it",
            title: "Silent alarm",
            question: "Will you take care of this alarm?\n\nThe other recipients then see that you are on it. The person who raised it sees nothing of this.",
            claimed: "{user} is on it",
            clear_hint: "Click: send all-clear",
            clear_question: "Is everything all right again?\n\nThe all-clear ends the alarm for everyone.",
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Claim {
    Done,
    /// Someone else was quicker.
    Taken(String),
    /// Not an open silent alarm.
    NotFound,
}

/// Records who takes care of an open alarm. The first one wins; the same person again is fine.
pub fn claim(conn: &rusqlite::Connection, id: &str, who: &str) -> store::DbResult<Claim> {
    let Some(i) = store::incident(conn, id)? else { return Ok(Claim::NotFound) };
    if i.source != SOURCE || i.status != "active" {
        return Ok(Claim::NotFound);
    }
    let mut state = i.alarm.clone().unwrap_or_default();
    if let Some(by) = &state.claimed_by {
        return Ok(if by.eq_ignore_ascii_case(who) { Claim::Done } else { Claim::Taken(by.clone()) });
    }
    let t = now();
    state.claimed_by = Some(who.to_string());
    state.claimed_at = Some(t);
    state.events.push(store::AlarmEvent { at: t, step: None, kind: "claimed".into() });
    store::set_alarm_reach(conn, id, &i.targets, &state)?;
    Ok(Claim::Done)
}

/// After claiming, the bar of the one who claimed does nothing for this long; then it offers
/// the all-clear.
pub const CLEAR_AFTER_SECONDS: i64 = 120;
/// Without an all-clear this long after claiming, the claim lapses and the alarm goes to every
/// desktop again, so it cannot stay quietly "taken care of".
pub const CLAIM_TIMEOUT_SECONDS: i64 = 300;

/// Seconds until the one who claimed may send the all-clear (0: now).
pub fn clear_in(state: &store::AlarmState, t: i64) -> i64 {
    state.claimed_at.map_or(0, |at| (at + CLEAR_AFTER_SECONDS - t).max(0))
}

/// A claim without all-clear for too long: drop it and send the alarm to everyone.
pub fn plan_claim_timeout(state: &store::AlarmState, t: i64) -> Option<(Vec<String>, store::AlarmState)> {
    let at = state.claimed_at?;
    if state.claimed_by.is_none() || t < at + CLAIM_TIMEOUT_SECONDS {
        return None;
    }
    let mut next = state.clone();
    next.claimed_by = None;
    next.claimed_at = None;
    next.events.push(store::AlarmEvent { at: t, step: None, kind: "claim_expired".into() });
    Some((Vec::new(), next))
}

#[derive(Debug, PartialEq)]
pub enum Clear {
    Done,
    /// Only the one who claimed it may, and only after CLEAR_AFTER_SECONDS.
    NotYours,
    TooEarly(i64),
    NotFound,
}

/// The one who took care of an alarm ends it from the desktop.
pub fn clear(conn: &rusqlite::Connection, id: &str, who: &str) -> store::DbResult<Clear> {
    let Some(i) = store::incident(conn, id)? else { return Ok(Clear::NotFound) };
    if i.source != SOURCE || i.status != "active" {
        return Ok(Clear::NotFound);
    }
    let state = i.alarm.clone().unwrap_or_default();
    if !state.claimed_by.as_deref().is_some_and(|by| by.eq_ignore_ascii_case(who)) {
        return Ok(Clear::NotYours);
    }
    let wait = clear_in(&state, now());
    if wait > 0 {
        return Ok(Clear::TooEarly(wait));
    }
    let mut next = state;
    next.events.push(store::AlarmEvent { at: now(), step: None, kind: "cleared".into() });
    store::set_alarm_reach(conn, id, &i.targets, &next)?;
    store::resolve_incident(conn, id, &format!("desktop:{who}"))?;
    Ok(Clear::Done)
}

/// How a desktop names its user in claims: "user (COMPUTER)".
pub fn desktop_name(user: &str, computer: &str) -> String {
    let user = clean(user.rsplit('\\').next().unwrap_or(""), 100).replace('\n', "");
    let computer = clean(computer, 64).replace('\n', "");
    if user.is_empty() || computer.is_empty() {
        return String::new();
    }
    format!("{user} ({})", computer.to_uppercase())
}

fn claim_answer(app: &App, id: &str, outcome: Claim) -> Api {
    match outcome {
        Claim::Done => {
            info!(id = %id, "silent alarm claimed");
            refresh(app);
            app.uplink_wake.notify_one();
            ok()
        }
        Claim::Taken(by) => Err((StatusCode::CONFLICT, format!("Already taken care of by {by}"))),
        Claim::NotFound => Err((StatusCode::NOT_FOUND, "No such open alarm".into())),
    }
}

#[derive(Deserialize)]
pub struct DesktopClaim {
    id: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    computer: String,
}

/// A recipient clicked the alarm on their bar. Only someone who sees the alarm may claim it.
pub async fn claim_from_desktop(State(app): State<App>, headers: HeaderMap, Json(form): Json<DesktopClaim>) -> Api {
    if !same(bearer(&headers), &app.cfg.client_token) {
        return Err((StatusCode::UNAUTHORIZED, "Client token required".into()));
    }
    let user = clean(form.user.rsplit('\\').next().unwrap_or(""), 100).replace('\n', "");
    let computer = clean(&form.computer, 64).replace('\n', "");
    if user.is_empty() || computer.is_empty() {
        return Err(bad("user and computer required"));
    }
    let lower = user.to_lowercase();
    let visible = app.live.read().unwrap().iter().any(|i| {
        i.id == form.id && !hidden_for(i, &computer) && {
            let person = app.directory.read().unwrap().users.get(&lower).cloned();
            crate::visible_with(i, &lower, &computer, person.as_ref(), &app.teams.read().unwrap())
        }
    });
    if !visible {
        return Err((StatusCode::NOT_FOUND, "No such open alarm".into()));
    }
    let who = desktop_name(&form.user, &form.computer);
    let outcome = { claim(&app.db.lock().unwrap(), &form.id, &who) }.map_err(internal)?;
    claim_answer(&app, &form.id, outcome)
}

/// The one who took care of an alarm sends the all-clear from their bar.
pub async fn clear_from_desktop(State(app): State<App>, headers: HeaderMap, Json(form): Json<DesktopClaim>) -> Api {
    if !same(bearer(&headers), &app.cfg.client_token) {
        return Err((StatusCode::UNAUTHORIZED, "Client token required".into()));
    }
    let who = desktop_name(&form.user, &form.computer);
    if who.is_empty() {
        return Err(bad("user and computer required"));
    }
    let outcome = { clear(&app.db.lock().unwrap(), &form.id, &who) }.map_err(internal)?;
    match outcome {
        Clear::Done => {
            info!(id = %form.id, by = %who, "silent alarm: all-clear from the desktop");
            refresh(&app);
            app.uplink_wake.notify_one();
            ok()
        }
        Clear::NotYours => Err((StatusCode::FORBIDDEN, "Only the one taking care of it can send the all-clear".into())),
        Clear::TooEarly(s) => Err((StatusCode::CONFLICT, format!("All-clear possible in {s} s"))),
        Clear::NotFound => Err((StatusCode::NOT_FOUND, "No such open alarm".into())),
    }
}

/// An administrator takes care of it from the web interface.
pub async fn claim_from_admin(State(app): State<App>, headers: HeaderMap, Path(id): Path<String>) -> Api {
    let who = actor(&app, &headers)?;
    let outcome = { claim(&app.db.lock().unwrap(), &id, &who) }.map_err(internal)?;
    claim_answer(&app, &id, outcome)
}

// ---- test alarms ----------------------------------------------------------------------

#[derive(Deserialize)]
pub struct TestMode {
    /// How long test mode stays on; 0 switches it off.
    minutes: i64,
}

pub async fn get_test_mode(State(app): State<App>, headers: HeaderMap) -> Api {
    actor(&app, &headers)?;
    let until = test_until(&app.db.lock().unwrap());
    Ok(Json(json!({"until": until, "now": now()})))
}

/// Test mode: every alarm raised with the hotkey is a test alarm, for a drill.
pub async fn set_test_mode(State(app): State<App>, headers: HeaderMap, Json(form): Json<TestMode>) -> Api {
    let by = actor(&app, &headers)?;
    let minutes = form.minutes.clamp(0, 8 * 60);
    let until = if minutes == 0 { 0 } else { now() + minutes * 60 };
    store::kv_set(&app.db.lock().unwrap(), "alarm_test_until", &until.to_string()).map_err(internal)?;
    info!(by = %by, minutes, "silent alarm test mode {}", if minutes == 0 { "off" } else { "on" });
    Ok(Json(json!({"until": until, "now": now()})))
}

#[derive(Deserialize)]
pub struct TestRaise {
    computer: String,
}

/// Raises a test alarm as if it came from `computer`, for trying the setup from the browser.
pub async fn raise_test(State(app): State<App>, headers: HeaderMap, Json(form): Json<TestRaise>) -> Api {
    let by = actor(&app, &headers)?;
    let computer = clean(&form.computer, 64).replace('\n', "");
    if computer.is_empty() {
        return Err(bad("computer required"));
    }
    let known = { store::client_seen_since(&app.db.lock().unwrap(), &computer.to_lowercase(), now() - 30 * 86_400) }
        .map_err(internal)?;
    if !known {
        return Err(bad("Unknown computer: it has to have the client running"));
    }
    let s = app.settings.read().unwrap().clone();
    let outcome = { raise_as(&app.db.lock().unwrap(), &s, &by, &computer, true) }.map_err(internal)?;
    match outcome {
        Outcome::Created(i) => {
            info!(by = %by, computer = %computer, id = %i.id, "test alarm raised from the web interface");
            refresh(&app);
            check_reach(&app);
            app.uplink_wake.notify_one();
            ok()
        }
        Outcome::Open => Err((StatusCode::CONFLICT, "An alarm from this computer is still open".into())),
        Outcome::Cooldown => Err((StatusCode::CONFLICT, "Wait a moment: the last alarm from there just ended".into())),
        Outcome::Limited => Err((StatusCode::TOO_MANY_REQUESTS, "Too many alarms in the last 10 minutes".into())),
    }
}

// ---- reaching someone ---------------------------------------------------------------

/// A desktop counts as online when it asked for updates this recently. Clients long-poll
/// with a 25 s wait, so a running one shows up at least every half minute.
pub const ONLINE_SECONDS: i64 = 90;
/// Events kept per alarm; older ones are dropped (a flapping connection must not grow it).
const MAX_EVENTS: usize = 50;

/// Recipients after the fallback: everyone, or the recipients plus the fallback ones.
/// `None` when the fallback cannot widen anything (off, or the alarm goes to everyone already).
pub fn widened(s: &store::Settings, targets: &[String]) -> Option<Vec<String>> {
    if targets.is_empty() {
        return None;
    }
    match s.alarm_fallback.as_str() {
        "all" => Some(Vec::new()),
        "targets" => Some(widen(targets, false, &s.alarm_fallback_targets)).filter(|out| out.len() > targets.len()),
        _ => None,
    }
}

/// Decides what an open alarm needs, given `reaches(targets)`: whether anyone online would
/// see it with those recipients. Returns the new recipients and state when something changed.
pub fn plan_reach(
    s: &store::Settings,
    targets: &[String],
    state: &store::AlarmState,
    t: i64,
    reaches: impl Fn(&[String]) -> bool,
) -> Option<(Vec<String>, store::AlarmState)> {
    let mut next_targets = targets.to_vec();
    let mut next = state.clone();
    let mut seen = reaches(&next_targets);
    if !seen && !next.fallback {
        if let Some(wider) = widened(s, &next_targets) {
            next_targets = wider;
            next.fallback = true;
            next.events.push(store::AlarmEvent { at: t, step: None, kind: "fallback".into() });
            seen = reaches(&next_targets);
        }
    }
    if seen == next.unseen {
        next.unseen = !seen;
        next.events.push(store::AlarmEvent { at: t, step: None, kind: if seen { "seen" } else { "unseen" }.into() });
    }
    if next.events.len() > MAX_EVENTS {
        let drop = next.events.len() - MAX_EVENTS;
        next.events.drain(..drop);
    }
    (next != *state || next_targets != targets).then_some((next_targets, next))
}

/// Checks every open alarm: widens it to the fallback recipients when none of its recipients
/// is online, and flags it when nobody at all would see it. Runs after each trigger and in
/// the housekeeping loop.
pub fn check_reach(app: &App) {
    let s = app.settings.read().unwrap().clone();
    let teams = app.teams.read().unwrap().clone();
    let mut changed = false;
    {
        let db = app.db.lock().unwrap();
        let open: Vec<Incident> = match store::open_by_source(&db, SOURCE) {
            Ok(list) => list.into_iter().filter(|i| i.status == "active").collect(),
            Err(e) => {
                warn!("checking silent alarms failed: {e}");
                return;
            }
        };
        if open.is_empty() {
            return;
        }
        let online = store::computers(&db, now() - ONLINE_SECONDS).unwrap_or_default();
        let dir = app.directory.read().unwrap();
        for i in open {
            let state = i.alarm.clone().unwrap_or_default();
            let reaches = |targets: &[String]| {
                let probe = Incident { targets: targets.to_vec(), ..i.clone() };
                online.iter().any(|c| {
                    let user = c.user.rsplit('\\').next().unwrap_or("").to_lowercase();
                    !hidden_for(&probe, &c.computer)
                        && crate::visible_with(&probe, &user, &c.computer, dir.users.get(&user), &teams)
                })
            };
            let t = now();
            let (mut targets, mut next) = (i.targets.clone(), state.clone());
            if let Some((all, lapsed)) = plan_claim_timeout(&next, t) {
                warn!(id = %i.id, title = %i.title, "silent alarm: no all-clear after claiming, sent to everyone again");
                (targets, next) = (all, lapsed);
            }
            if let Some((wider, escalated)) = plan_escalation(&s, &targets, &next, i.created_at, t) {
                warn!(id = %i.id, title = %i.title, step = escalated.escalated, "silent alarm: nobody took care of it, escalated");
                (targets, next) = (wider, escalated);
            }
            if let Some(reached) = plan_reach(&s, &targets, &next, t, reaches) {
                (targets, next) = reached;
            }
            if next == state && targets == i.targets {
                continue;
            }
            if next.fallback && !state.fallback {
                warn!(id = %i.id, title = %i.title, "silent alarm: no recipient online, sent to the fallback recipients");
            }
            if next.unseen && !state.unseen {
                warn!(id = %i.id, title = %i.title, "silent alarm: NOBODY online would see it");
            } else if !next.unseen && state.unseen {
                info!(id = %i.id, "silent alarm: someone online sees it again");
            }
            if let Err(e) = store::set_alarm_reach(&db, &i.id, &targets, &next) {
                warn!("saving silent alarm state failed: {e}");
                continue;
            }
            changed = true;
        }
    }
    if changed {
        refresh(app);
        app.uplink_wake.notify_one();
    }
}

pub async fn trigger(State(app): State<App>, headers: HeaderMap, Json(form): Json<Trigger>) -> Api {
    if !same(bearer(&headers), &app.cfg.client_token) {
        return Err((StatusCode::UNAUTHORIZED, "Client token required".into()));
    }
    let s = app.settings.read().unwrap().clone();
    if !s.alarm_enabled {
        return Err((StatusCode::NOT_FOUND, "Silent alarm is off".into()));
    }
    let user = clean(form.user.rsplit('\\').next().unwrap_or(""), 64).replace('\n', "");
    let computer = clean(&form.computer, 64).replace('\n', "");
    if user.is_empty() || computer.is_empty() {
        return Err(bad("user and computer required"));
    }
    // Where the request came from, for the log (the server usually sits behind a proxy).
    let via = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|v| clean(v, 100))
        .unwrap_or_else(|| "-".into());
    // Only desktops that have connected before: the client token alone, used from a script,
    // cannot raise alarms for invented computers.
    let lower = computer.to_lowercase();
    let known = app.seen.lock().unwrap().contains_key(&lower) || {
        store::client_seen_since(&app.db.lock().unwrap(), &lower, now() - crate::uplink::ACTIVE_WINDOW)
    }
    .map_err(internal)?;
    if !known {
        warn!(user = %user, computer = %computer, via = %via, "silent alarm from an unknown computer refused");
        return Err((StatusCode::FORBIDDEN, "Unknown computer".into()));
    }
    let outcome = { raise(&app.db.lock().unwrap(), &s, &user, &computer) }.map_err(internal)?;
    let result = match &outcome {
        Outcome::Created(i) => {
            warn!(user = %user, computer = %computer, via = %via, id = %i.id, "SILENT ALARM raised");
            refresh(&app);
            check_reach(&app);
            app.uplink_wake.notify_one();
            "created"
        }
        Outcome::Open => {
            info!(user = %user, computer = %computer, via = %via, "silent alarm repeated while still open");
            "open"
        }
        Outcome::Cooldown => {
            info!(user = %user, computer = %computer, via = %via, "silent alarm within cooldown, ignored");
            "cooldown"
        }
        Outcome::Limited => {
            warn!(user = %user, computer = %computer, via = %via, "silent alarm refused: too many alarms in 10 minutes");
            "limited"
        }
    };
    Ok(Json(json!({"ok": true, "result": result})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_are_normalised_and_guarded() {
        assert_eq!(parse_hotkey("ctrl+shift+f12").as_deref(), Some("Ctrl+Shift+F12"));
        assert_eq!(parse_hotkey("Ctrl+Alt+Shift+H").as_deref(), Some("Ctrl+Alt+Shift+H"));
        assert_eq!(parse_hotkey("AltGr+Umschalt+h").as_deref(), Some("Ctrl+Alt+Shift+H"), "AltGr is Ctrl+Alt");
        assert_eq!(parse_hotkey("Ctrl+Alt+Q"), None, "AltGr+Q types @ on German keyboards");
        assert_eq!(parse_hotkey("AltGr+E"), None);
        assert_eq!(parse_hotkey("AltGr+Ctrl+Shift+H"), None, "Ctrl twice");
        assert_eq!(parse_hotkey("Ctrl+Alt+F9").as_deref(), Some("Ctrl+Alt+F9"), "function keys type nothing");
        assert_eq!(parse_hotkey(&store::Settings::default().alarm_hotkey).as_deref(), Some("Ctrl+Alt+Shift+H"));
        assert_eq!(parse_hotkey("Strg + Umschalt + ü").as_deref(), Some("Ctrl+Shift+Ü"));
        assert_eq!(parse_hotkey("Shift+Alt+Ctrl+x").as_deref(), Some("Ctrl+Alt+Shift+X"));
        assert_eq!(parse_hotkey("Win+F9").as_deref(), Some("Win+F9"));
        assert_eq!(parse_hotkey("Ctrl+C"), None, "one modifier is not enough for a character");
        assert_eq!(parse_hotkey("Shift+F12"), None, "needs Ctrl, Alt or Win");
        assert_eq!(parse_hotkey("Ctrl+Shift"), None, "needs a key");
        assert_eq!(parse_hotkey("Ctrl+Shift+A+B"), None);
        assert_eq!(parse_hotkey("Ctrl+Ctrl+A"), None);
        assert_eq!(parse_hotkey("Ctrl+F25"), None);
        assert_eq!(parse_hotkey(""), None);
    }

    #[test]
    fn templates_and_origin() {
        assert_eq!(fill("Help: {user} at {computer}", "anna", "PC-07"), "Help: anna at PC-07");
        assert_eq!(origin("CORP\\Anna", " PC-07 "), "pc-07/anna");
    }

    fn settings() -> store::Settings {
        store::Settings {
            alarm_enabled: true,
            alarm_title: "Help needed: {user} at {computer}".into(),
            alarm_targets: vec!["host:PC-RECEPTION-*".into()],
            ..store::Settings::default()
        }
    }

    #[test]
    fn alarm_is_raised_once_then_damped() {
        let conn = store::open(":memory:").unwrap();
        let s = settings();
        let Outcome::Created(i) = raise(&conn, &s, "anna", "pc-07").unwrap() else { panic!("not created") };
        assert_eq!(i.title, "Help needed: anna at PC-07");
        assert_eq!(i.targets, vec!["host:PC-RECEPTION-*".to_string()]);
        assert_eq!(i.created_by, "alarm:anna@PC-07");
        assert_eq!(i.severity, "alarm", "its own kind, colour and sound");
        assert!(hidden_for(&i, "PC-07"), "silent on the computer where it was raised");
        assert!(!hidden_for(&i, "PC-070"), "other computers see it");
        assert_eq!(raise(&conn, &s, "anna", "pc-07").unwrap(), Outcome::Open);
        store::resolve_incident(&conn, &i.id, "admin").unwrap();
        assert_eq!(raise(&conn, &s, "anna", "pc-07").unwrap(), Outcome::Cooldown);
        let none = store::Settings { alarm_cooldown_seconds: 0, ..s.clone() };
        assert!(matches!(raise(&conn, &none, "anna", "pc-07").unwrap(), Outcome::Created(_)));
    }

    #[test]
    fn many_alarms_hit_the_global_limit() {
        let conn = store::open(":memory:").unwrap();
        let s = settings();
        for n in 0..BURST_LIMIT {
            assert!(matches!(raise(&conn, &s, "u", &format!("pc-{n}")).unwrap(), Outcome::Created(_)));
        }
        assert_eq!(raise(&conn, &s, "u", "pc-99").unwrap(), Outcome::Limited);
    }

    #[test]
    fn the_hub_can_end_alarms_but_nothing_else() {
        let conn = store::open(":memory:").unwrap();
        let Outcome::Created(alarm) = raise(&conn, &settings(), "anna", "pc-07").unwrap() else {
            panic!("not created")
        };
        let other = Incident { id: "manual-1".into(), source: "manual".into(), ext_key: None, ..(*alarm).clone() };
        store::insert_incident(&conn, &other).unwrap();
        let ids = vec![alarm.id.clone(), other.id.clone(), "unknown".into()];
        assert_eq!(crate::uplink::resolve_alarms(&conn, "hub:Provider", &ids).unwrap(), 1);
        let ended = store::incident(&conn, &alarm.id).unwrap().unwrap();
        assert_eq!((ended.status.as_str(), ended.resolved_by.as_deref()), ("resolved", Some("hub:Provider")));
        assert_eq!(store::incident(&conn, "manual-1").unwrap().unwrap().status, "active");
        assert_eq!(crate::uplink::resolve_alarms(&conn, "hub:Provider", &ids).unwrap(), 0, "repeats are harmless");
    }

    #[test]
    fn fallback_widens_once_and_unseen_is_flagged() {
        let s = store::Settings {
            alarm_fallback: "targets".into(),
            alarm_fallback_targets: vec!["team:Haustechnik".into()],
            ..settings()
        };
        let start = vec!["host:PC-RECEPTION-*".to_string()];
        let fresh = store::AlarmState::default();
        // Someone among the recipients is online: nothing to do.
        assert_eq!(plan_reach(&s, &start, &fresh, 10, |_| true), None);
        // Nobody among them, but the fallback group is online.
        let (targets, state) = plan_reach(&s, &start, &fresh, 10, |t| t.len() > 1).unwrap();
        assert_eq!(targets, vec!["host:PC-RECEPTION-*".to_string(), "team:Haustechnik".to_string()]);
        assert!(state.fallback && !state.unseen);
        assert_eq!(state.events.len(), 1);
        // Stable afterwards, and the fallback is not added twice.
        assert_eq!(plan_reach(&s, &targets, &state, 20, |t| t.len() > 1), None);
        // The fallback group goes offline too: flagged once, cleared when someone is back.
        let (same_targets, unseen) = plan_reach(&s, &targets, &state, 30, |_| false).unwrap();
        assert_eq!(same_targets, targets);
        assert!(unseen.unseen);
        assert_eq!(plan_reach(&s, &targets, &unseen, 40, |_| false), None);
        let (_, back) = plan_reach(&s, &targets, &unseen, 50, |_| true).unwrap();
        assert!(!back.unseen);
        assert_eq!(back.events.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>(), ["fallback", "unseen", "seen"]);
    }

    #[test]
    fn fallback_to_everyone_or_off() {
        let start = vec!["host:PC-RECEPTION-*".to_string()];
        let all = store::Settings { alarm_fallback: "all".into(), ..settings() };
        let (targets, _) = plan_reach(&all, &start, &Default::default(), 1, |t| t.is_empty()).unwrap();
        assert!(targets.is_empty(), "everyone");
        let off = store::Settings { alarm_fallback: "off".into(), ..settings() };
        let (targets, state) = plan_reach(&off, &start, &Default::default(), 1, |_| false).unwrap();
        assert_eq!(targets, start);
        assert!(state.unseen && !state.fallback);
        // An alarm for everyone cannot be widened; it is only flagged.
        let (targets, state) = plan_reach(&all, &[], &Default::default(), 1, |_| false).unwrap();
        assert!(targets.is_empty() && state.unseen && !state.fallback);
    }

    #[test]
    fn all_clear_only_by_the_one_who_claimed_and_after_a_while() {
        let conn = store::open(":memory:").unwrap();
        let Outcome::Created(i) = raise(&conn, &settings(), "anna", "PC-07").unwrap() else { panic!() };
        assert_eq!(clear(&conn, &i.id, "maier (PC-HAUS-01)").unwrap(), Clear::NotYours, "nobody claimed it yet");
        assert_eq!(claim(&conn, &i.id, "maier (PC-HAUS-01)").unwrap(), Claim::Done);
        assert_eq!(clear(&conn, &i.id, "huber (PC-HAUS-02)").unwrap(), Clear::NotYours);
        assert!(matches!(clear(&conn, &i.id, "maier (PC-HAUS-01)").unwrap(), Clear::TooEarly(s) if s > 100));
        // Two minutes later.
        let mut state = store::incident(&conn, &i.id).unwrap().unwrap().alarm.unwrap();
        state.claimed_at = Some(now() - CLEAR_AFTER_SECONDS);
        store::set_alarm_reach(&conn, &i.id, &i.targets, &state).unwrap();
        assert_eq!(clear_in(&state, now()), 0);
        assert_eq!(clear(&conn, &i.id, "MAIER (pc-haus-01)").unwrap(), Clear::Done);
        let ended = store::incident(&conn, &i.id).unwrap().unwrap();
        assert_eq!(ended.status, "resolved");
        assert_eq!(ended.resolved_by.as_deref(), Some("desktop:MAIER (pc-haus-01)"));
        assert_eq!(ended.alarm.unwrap().events.last().unwrap().kind, "cleared");
        assert_eq!(clear(&conn, &i.id, "maier (PC-HAUS-01)").unwrap(), Clear::NotFound);
        assert_eq!(desktop_name("DOM\\maier", "pc-haus-01"), "maier (PC-HAUS-01)");
        assert_eq!(desktop_name("", "pc"), "");
    }

    #[test]
    fn claim_lapses_without_all_clear_and_goes_to_everyone() {
        let claimed = store::AlarmState {
            claimed_by: Some("maier (PC-HAUS-01)".into()),
            claimed_at: Some(1000),
            ..Default::default()
        };
        assert!(plan_claim_timeout(&claimed, 1000 + CLAIM_TIMEOUT_SECONDS - 1).is_none());
        let (targets, next) = plan_claim_timeout(&claimed, 1000 + CLAIM_TIMEOUT_SECONDS).unwrap();
        assert!(targets.is_empty(), "everyone");
        assert!(next.claimed_by.is_none() && next.claimed_at.is_none());
        assert_eq!(next.events.last().unwrap().kind, "claim_expired");
        assert!(plan_claim_timeout(&next, 99_999).is_none(), "only once");
        assert!(plan_claim_timeout(&Default::default(), 99_999).is_none());
    }

    #[test]
    fn first_claim_wins() {
        let conn = store::open(":memory:").unwrap();
        let Outcome::Created(i) = raise(&conn, &settings(), "anna", "PC-07").unwrap() else { panic!() };
        assert_eq!(claim(&conn, &i.id, "maier (PC-HAUS-01)").unwrap(), Claim::Done);
        assert_eq!(claim(&conn, &i.id, "MAIER (pc-haus-01)").unwrap(), Claim::Done, "same person again");
        assert_eq!(claim(&conn, &i.id, "huber (PC-HAUS-02)").unwrap(), Claim::Taken("maier (PC-HAUS-01)".into()));
        let state = store::incident(&conn, &i.id).unwrap().unwrap().alarm.unwrap();
        assert_eq!(state.claimed_by.as_deref(), Some("maier (PC-HAUS-01)"));
        assert_eq!(state.events.last().unwrap().kind, "claimed");
        assert_eq!(claim(&conn, "nope", "x").unwrap(), Claim::NotFound);
        store::resolve_incident(&conn, &i.id, "admin").unwrap();
        let Outcome::Created(_) =
            raise(&conn, &store::Settings { alarm_cooldown_seconds: 0, ..settings() }, "anna", "PC-07").unwrap()
        else {
            panic!()
        };
        assert_eq!(claim(&conn, &i.id, "huber").unwrap(), Claim::NotFound, "resolved alarms cannot be claimed");
    }

    #[test]
    fn escalation_widens_step_by_step_until_claimed() {
        let step = |minutes, all, targets: &[&str]| store::EscalationStep {
            minutes,
            all,
            targets: targets.iter().map(|t| t.to_string()).collect(),
        };
        let s = store::Settings {
            alarm_escalation: vec![
                step(2, false, &["team:Haustechnik"]),
                step(5, false, &["team:Leitung"]),
                step(10, true, &[]),
            ],
            ..settings()
        };
        let start = vec!["host:PC-EMPFANG-*".to_string()];
        let fresh = store::AlarmState::default();
        assert_eq!(plan_escalation(&s, &start, &fresh, 0, 119), None, "not yet");
        let (t1, s1) = plan_escalation(&s, &start, &fresh, 0, 120).unwrap();
        assert_eq!(t1, ["host:PC-EMPFANG-*", "team:Haustechnik"]);
        assert_eq!(s1.escalated, 1);
        assert_eq!(plan_escalation(&s, &t1, &s1, 0, 200), None, "step 1 is applied once");
        // Several steps due at once (server was down): all of them, in order.
        let (t3, s3) = plan_escalation(&s, &t1, &s1, 0, 700).unwrap();
        assert!(t3.is_empty(), "the last step goes to everyone");
        assert_eq!(s3.escalated, 3);
        assert_eq!(s3.events.iter().filter_map(|e| e.step).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(plan_escalation(&s, &t3, &s3, 0, 9999), None, "nothing after the last step");
        // Claimed: escalation stops.
        let claimed = store::AlarmState { claimed_by: Some("maier".into()), ..s1 };
        assert_eq!(plan_escalation(&s, &t1, &claimed, 0, 700), None);
    }

    #[test]
    fn test_alarms_never_hold_up_real_ones() {
        let conn = store::open(":memory:").unwrap();
        let s = settings();
        let Outcome::Created(drill) = raise_as(&conn, &s, "anna", "pc-07", true).unwrap() else { panic!() };
        assert!(drill.title.starts_with("TEST ALARM – "));
        assert!(drill.alarm.as_ref().unwrap().test);
        // A real alarm from the same desktop while the test is open: the test ends, the alarm is raised.
        let Outcome::Created(real) = raise(&conn, &s, "anna", "pc-07").unwrap() else { panic!("real alarm held up") };
        assert!(!real.alarm.as_ref().unwrap().test);
        assert_eq!(store::incident(&conn, &drill.id).unwrap().unwrap().status, "resolved");
        // A test while a real alarm is open changes nothing.
        assert_eq!(raise_as(&conn, &s, "anna", "pc-07", true).unwrap(), Outcome::Open);
        // Tests do not use up the burst limit for real alarms.
        let mut n = 0;
        while matches!(raise_as(&conn, &s, "u", &format!("t-{n}"), true).unwrap(), Outcome::Created(_)) {
            n += 1;
        }
        assert_eq!(raise_as(&conn, &s, "u", "t-99", true).unwrap(), Outcome::Limited);
        assert!(matches!(raise(&conn, &s, "u", "pc-99").unwrap(), Outcome::Created(_)));
        // Test mode makes hotkey alarms tests.
        let conn = store::open(":memory:").unwrap();
        store::kv_set(&conn, "alarm_test_until", &(now() + 600).to_string()).unwrap();
        let Outcome::Created(i) = raise(&conn, &s, "bob", "pc-08").unwrap() else { panic!() };
        assert!(i.alarm.unwrap().test);
    }

    #[test]
    fn automatic_end() {
        let conn = store::open(":memory:").unwrap();
        let s = store::Settings { alarm_minutes: 15, ..settings() };
        let Outcome::Created(i) = raise(&conn, &s, "anna", "pc-07").unwrap() else { panic!("not created") };
        assert_eq!(i.ends_at, Some(i.created_at + 900));
    }
}
