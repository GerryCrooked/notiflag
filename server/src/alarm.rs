//! Silent alarm: a user presses a hotkey on a desktop and the server raises a message for
//! everyone or for chosen recipients. The desktop that triggered it shows nothing.
//!
//! Desktops call `POST /api/client/alarm` with the client token; the message is an ordinary
//! incident (source `alarm`, external key `<computer>/<user>`), so targeting, delivery, history
//! and resolving work as for every other message. Abuse and false alarms are damped by the
//! settings (off by default), a per-desktop cooldown, a global limit and by only accepting
//! computers that have connected before.

use crate::entra::Verified;
use crate::rulesets::{MAX_MESSAGE, MAX_NAME, MAX_TITLE};
use crate::store::{self, now, AlarmPlan, AlarmRule, Incident};
use crate::{
    actor, admin, bad, bearer, check_targets, clean, i18n, internal, matches_any, ok, refresh, same, Api, App, Desk,
    HttpError,
};
use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::json;
use tracing::{info, warn};

/// How long an alarm waits for the check of the Entra ID account before it goes out without it.
const ACCOUNT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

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
///
/// On a terminal server the others have screens of their own and may be the ones to help. There
/// it is hidden from the user who raised it instead, on every computer: their own PC, from which
/// they work on the terminal server, must not show it either.
///
/// The other way round, the key combination may reach the PC although its user looks at a remote
/// session: that session must not show it. Colleagues with the same account at other PCs do see it.
pub fn hidden_for(i: &Incident, user: &str, computer: &str) -> bool {
    let Some((host, who)) = i.ext_key.as_deref().filter(|_| i.source == SOURCE).and_then(|k| k.split_once('/')) else {
        return false;
    };
    let (user, computer) = (store::short_user(user), computer.trim().to_lowercase());
    let state = i.alarm.as_ref();
    if state.is_some_and(|a| a.device == computer && !computer.is_empty()) {
        return true;
    }
    if state.is_some_and(|a| a.shared_host) {
        who == user
    } else {
        host == computer || (who == user && state.is_some_and(|a| a.own_sessions.contains(&computer)))
    }
}

// ---- rules: other recipients depending on who raises the alarm ------------------------------

/// The first enabled rule that fits whoever raises the alarm.
pub(crate) fn pick_rule<'a>(rules: &'a [AlarmRule], desk: &Desk, teams: &[store::Team]) -> Option<&'a AlarmRule> {
    rules.iter().find(|r| r.enabled && matches_any(&r.sources, desk, teams))
}

/// What applies to an alarm raised now: the rule's values, and the standard ones where it has none.
pub fn plan_for(s: &store::Settings, rule: Option<&AlarmRule>) -> AlarmPlan {
    let own_fallback = rule.and_then(|r| r.fallback.clone().map(|f| (f, r.fallback_targets.clone())));
    let (fallback, fallback_targets) =
        own_fallback.unwrap_or_else(|| (s.alarm_fallback.clone(), s.alarm_fallback_targets.clone()));
    AlarmPlan {
        rule_id: rule.map(|r| r.id.clone()).unwrap_or_default(),
        rule: rule.map(|r| r.name.clone()).unwrap_or_default(),
        targets: rule.map_or(&s.alarm_targets, |r| &r.targets).clone(),
        escalation: rule.and_then(|r| r.escalation.as_ref()).unwrap_or(&s.alarm_escalation).clone(),
        fallback,
        fallback_targets,
    }
}

/// The plan fixed when the alarm was raised; the settings for alarms from before 0.10.
fn plan_of(s: &store::Settings, state: &store::AlarmState) -> AlarmPlan {
    state.plan.clone().unwrap_or_else(|| plan_for(s, None))
}

/// Everything a rule names: who raises the alarm and who gets it.
pub fn rule_targets(r: &AlarmRule) -> impl Iterator<Item = &String> {
    let steps = r.escalation.iter().flatten().flat_map(|step| step.targets.iter());
    r.sources.iter().chain(&r.targets).chain(&r.fallback_targets).chain(steps)
}

/// The rule for a user at a computer. `account` is the Entra ID account proved with the request;
/// without one, the account the same user proved last from that computer counts (clients before
/// 0.10 do not send it with an alarm).
fn rule_for(
    app: &App,
    user: &str,
    computer: &str,
    account: Option<Verified>,
) -> Result<(Option<AlarmRule>, bool), HttpError> {
    let stored = || store::session_account(&app.db.lock().unwrap(), &computer.to_lowercase(), user);
    let account = match account {
        Some(account) => Some(account),
        None if app.cfg.entra.is_some() => stored().map_err(internal)?.map(|oid| Verified { oid }),
        None => None,
    };
    let user = store::short_user(user);
    let person = app.directory.read().unwrap().users.get(&user).cloned();
    let teams = app.teams.read().unwrap().clone();
    let snapshot = app.entra.read().unwrap();
    let desk =
        Desk { user: &user, computer, person: person.as_ref(), entra: account.as_ref(), snapshot: Some(&snapshot) };
    let rules = app.alarm_rules.read().unwrap().clone();
    Ok((pick_rule(&rules, &desk, &teams).cloned(), account.is_some()))
}

/// Where a notification group is used, so that it cannot be deleted.
#[derive(Debug, PartialEq)]
pub enum Place {
    Settings,
    /// Admin recipients of the message shown when the server is out of reach.
    Offline,
    /// A rule of the silent alarm, by name.
    Rule(String),
    /// A rule for monitoring events, by pattern.
    Monitoring(String),
    /// An integration, by name.
    Integration(String),
    /// A message that is not over, by title.
    Message(String),
}

pub fn is_team(target: &str, name: &str) -> bool {
    target.split_once(':').is_some_and(|(kind, v)| kind == "team" && v.trim().eq_ignore_ascii_case(name))
}

/// Everything an open message names: its recipients, and for a silent alarm those it may still
/// escalate or fall back to.
fn message_targets(i: &Incident) -> impl Iterator<Item = &String> {
    let plan = i.alarm.iter().filter_map(|a| a.plan.as_ref());
    let planned = plan.flat_map(|p| {
        let steps = p.escalation.iter().flat_map(|step| &step.targets);
        p.targets.iter().chain(&p.fallback_targets).chain(steps)
    });
    i.targets.iter().chain(planned)
}

/// The groups an integration names that do not exist (any more). They reach nobody.
pub fn missing_teams<'a>(i: &'a store::Integration, teams: &[store::Team]) -> Vec<&'a str> {
    let named = i.targets.iter().filter_map(|t| t.strip_prefix("team:")).map(str::trim);
    named.filter(|name| !teams.iter().any(|t| t.name.eq_ignore_ascii_case(name))).collect()
}

/// Where else a group is used: integrations and messages that are not over.
pub fn team_used_now(integrations: &[store::Integration], open: &[Incident], name: &str) -> Option<Place> {
    if let Some(i) = integrations.iter().find(|i| i.targets.iter().any(|t| is_team(t, name))) {
        return Some(Place::Integration(i.name.clone()));
    }
    open.iter().find(|i| message_targets(i).any(|t| is_team(t, name))).map(|i| Place::Message(i.title.clone()))
}

pub fn team_used(s: &store::Settings, rules: &[AlarmRule], monitoring: &[store::Rule], name: &str) -> Option<Place> {
    let steps = s.alarm_escalation.iter().flat_map(|step| &step.targets);
    if s.alarm_targets.iter().chain(&s.alarm_fallback_targets).chain(steps).any(|t| is_team(t, name)) {
        return Some(Place::Settings);
    }
    if s.offline_admin_recipients.iter().any(|t| is_team(t, name)) {
        return Some(Place::Offline);
    }
    if let Some(r) = rules.iter().find(|r| rule_targets(r).any(|t| is_team(t, name))) {
        return Some(Place::Rule(r.name.clone()));
    }
    monitoring.iter().find(|r| r.targets.iter().any(|t| is_team(t, name))).map(|r| Place::Monitoring(r.pattern.clone()))
}

pub fn rename_in<'a>(lists: impl IntoIterator<Item = &'a mut Vec<String>>, old: &str, new: &str) -> bool {
    let mut used = false;
    for target in lists.into_iter().flatten().filter(|t| is_team(t, old)) {
        *target = format!("team:{new}");
        used = true;
    }
    used
}

/// Carries the new name of a notification group into the settings; returns whether it was used.
pub fn rename_team(s: &mut store::Settings, old: &str, new: &str) -> bool {
    let mut lists: Vec<&mut Vec<String>> =
        vec![&mut s.alarm_targets, &mut s.alarm_fallback_targets, &mut s.offline_admin_recipients];
    lists.extend(s.alarm_escalation.iter_mut().map(|step| &mut step.targets));
    rename_in(lists, old, new)
}

/// The same for the rules of the silent alarm.
pub fn rename_team_in_rules(rules: &mut [AlarmRule], old: &str, new: &str) -> bool {
    let mut lists: Vec<&mut Vec<String>> = Vec::new();
    for r in rules {
        lists.extend([&mut r.sources, &mut r.targets, &mut r.fallback_targets]);
        lists.extend(r.escalation.iter_mut().flatten().map(|step| &mut step.targets));
    }
    rename_in(lists, old, new)
}

/// The same for the rules for monitoring events.
pub fn rename_team_in_monitoring(rules: &mut [store::Rule], old: &str, new: &str) -> bool {
    rename_in(rules.iter_mut().map(|r| &mut r.targets), old, new)
}

/// The same for an integration.
pub fn rename_team_in_integration(i: &mut store::Integration, old: &str, new: &str) -> bool {
    rename_in([&mut i.targets], old, new)
}

/// The same for a message, with everything a silent alarm still plans to do.
pub fn rename_team_in_incident(i: &mut Incident, old: &str, new: &str) -> bool {
    let mut lists: Vec<&mut Vec<String>> = vec![&mut i.targets];
    if let Some(plan) = i.alarm.as_mut().and_then(|a| a.plan.as_mut()) {
        lists.extend([&mut plan.targets, &mut plan.fallback_targets]);
        lists.extend(plan.escalation.iter_mut().map(|step| &mut step.targets));
    }
    rename_in(lists, old, new)
}

#[derive(Deserialize)]
pub struct Trigger {
    #[serde(default)]
    user: String,
    #[serde(default)]
    computer: String,
    /// The computer in front of a remote session (clients from 0.14 on).
    #[serde(default)]
    device: String,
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

/// Decides and, when allowed, stores the alarm; a test alarm while test mode is on.
#[cfg(test)]
pub fn raise(conn: &rusqlite::Connection, s: &store::Settings, user: &str, computer: &str) -> store::DbResult<Outcome> {
    raise_as(conn, s, None, user, computer, None)
}

/// Raises an alarm under `rule`, or the standard settings without one. `test_by` makes it a test
/// alarm whatever the mode, raised by that admin as if from `user` at `computer`. Everything is
/// taken as arguments so that this can be tested without a running server.
///
/// A real alarm is never held up by a test: an open test alarm from the same desktop is
/// resolved, and neither the cooldown nor the burst limit count tests.
pub fn raise_as(
    conn: &rusqlite::Connection,
    s: &store::Settings,
    rule: Option<&AlarmRule>,
    user: &str,
    computer: &str,
    test_by: Option<&str>,
) -> store::DbResult<Outcome> {
    raise_from(conn, s, rule, user, computer, "", test_by)
}

/// The same with `device`, the computer in front of a remote session: the message names it, because
/// that is where help is needed. Empty if there is none or it is not known.
pub fn raise_from(
    conn: &rusqlite::Connection,
    s: &store::Settings,
    rule: Option<&AlarmRule>,
    user: &str,
    computer: &str,
    device: &str,
    test_by: Option<&str>,
) -> store::DbResult<Outcome> {
    let key = origin(user, computer);
    let t = now();
    let test = test_by.is_some() || test_until(conn) > t;
    if let Some(last) = store::latest_by_key(conn, SOURCE, &key)? {
        let last_test = last.alarm.as_ref().is_some_and(|a| a.test);
        let open = last.status == "active" || last.status == "draft";
        if open && last_test && !test {
            store::resolve_incident(conn, &last.id, "alarm:real-alarm")?;
        } else if open {
            return Ok(Outcome::Open);
        } else if !test && !last_test && last.created_at > t - s.alarm_cooldown_seconds {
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
    let several = |computer: &str| -> store::DbResult<bool> {
        Ok(store::is_terminal(conn, computer)? || store::others_signed_in(conn, computer, user, t - ONLINE_SECONDS)?)
    };
    let host = computer.trim().to_lowercase();
    let shared_host = several(&host)?;
    let own_sessions = store::terminals_of(conn, user, t - ONLINE_SECONDS)?;
    let device = Some(device.trim().to_lowercase()).filter(|d| *d != host).unwrap_or_default();
    let place = if device.is_empty() {
        shown_computer.clone()
    } else {
        i18n::text(&s.language, "alarm_device_via")
            .replace("{device}", &device.to_uppercase())
            .replace("{computer}", &shown_computer)
    };
    // From one terminal server to the next: the colleagues on the first one do see the alarm.
    let device = if several(&device)? { String::new() } else { device };
    let plan = plan_for(s, rule);
    let test_as = test_by.filter(|by| !by.eq_ignore_ascii_case(user)).map(|_| user.to_string()).unwrap_or_default();
    let user = test_by.unwrap_or(user); // named in the message and the history
    let own_title = rule.and_then(|r| r.title.as_deref()).unwrap_or(&s.alarm_title);
    let own_message = rule.and_then(|r| r.message.as_deref()).unwrap_or(&s.alarm_message);
    let prefix = if test { i18n::text(&s.language, "alarm_test_prefix") } else { String::new() };
    let title = i18n::or_standard(own_title, &s.language, "alarm_title_default");
    let message = i18n::or_standard(own_message, &s.language, "alarm_message_default");
    let incident = Incident {
        id: uuid::Uuid::new_v4().to_string(),
        title: clean(&format!("{prefix}{}", fill(&title, user, &place)), 120).replace('\n', " "),
        message: clean(&fill(&message, user, &place), 1500),
        severity: SOURCE.into(),
        targets: plan.targets.clone(),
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
        alarm: Some(store::AlarmState {
            test,
            test_as,
            shared_host,
            device,
            own_sessions,
            plan: Some(plan),
            ..Default::default()
        }),
    };
    store::insert_incident(conn, &incident)?;
    Ok(Outcome::Created(Box::new(incident)))
}

/// Settings checks that need the running server (recipients must exist).
pub fn check_settings(app: &App, s: &mut store::Settings) -> Result<(), HttpError> {
    s.alarm_targets = check_targets(app, &s.alarm_targets)?;
    check_fallback(app, &s.alarm_fallback, &mut s.alarm_fallback_targets)?;
    check_steps(app, &mut s.alarm_escalation)
}

fn check_fallback(app: &App, fallback: &str, targets: &mut Vec<String>) -> Result<(), HttpError> {
    if !FALLBACKS.contains(&fallback) {
        return Err(bad("alarm_fallback must be off, targets or all"));
    }
    *targets = check_targets(app, targets)?;
    if fallback == "targets" && targets.is_empty() {
        return Err(bad("err_fallback_targets"));
    }
    Ok(())
}

/// One rule as it is stored: checked like the standard settings. Names and ids are checked
/// against the other rules where the list is put together.
pub(crate) fn check_rule(app: &App, r: &mut AlarmRule) -> Result<(), HttpError> {
    tidy_rule(r)?;
    r.sources = check_targets(app, &r.sources)?;
    r.targets = check_targets(app, &r.targets)?;
    match &r.fallback {
        Some(fallback) => check_fallback(app, fallback, &mut r.fallback_targets)?,
        None => r.fallback_targets.clear(),
    }
    if let Some(steps) = &mut r.escalation {
        check_steps(app, steps)?;
    }
    Ok(())
}

/// The part of the checks that needs no running server.
pub(crate) fn tidy_rule(r: &mut AlarmRule) -> Result<(), HttpError> {
    r.name = clean(&r.name, MAX_NAME).replace('\n', " ");
    if r.name.is_empty() {
        return Err(bad("err_alarm_rule_name"));
    }
    r.tags = crate::rulesets::clean_tags(&r.tags)?;
    if r.sources.is_empty() {
        return Err(bad("err_alarm_rule_sources"));
    }
    // Only what describes a desktop of this server, so nothing from add-ons (customers of a hub).
    if r.sources.iter().any(|t| !crate::TARGET_KINDS.contains(&t.split(':').next().unwrap_or(""))) {
        return Err(bad("err_target_kind"));
    }
    let own = |text: &Option<String>, max| text.as_deref().map(|t| clean(t, max)).filter(|t| !t.is_empty());
    r.title = own(&r.title, MAX_TITLE).map(|t| t.replace('\n', " "));
    r.message = own(&r.message, MAX_MESSAGE);
    Ok(())
}

fn check_steps(app: &App, steps: &mut [store::EscalationStep]) -> Result<(), HttpError> {
    if steps.len() > MAX_STEPS {
        return Err(bad("err_escalation_max"));
    }
    for step in steps.iter_mut() {
        if !(1..=MAX_STEP_MINUTES).contains(&step.minutes) {
            return Err(bad("err_escalation_minutes"));
        }
        step.targets = if step.all { Vec::new() } else { check_targets(app, &step.targets)? };
        if !step.all && step.targets.is_empty() {
            return Err(bad("err_escalation_targets"));
        }
    }
    steps.sort_by_key(|step| step.minutes);
    Ok(())
}

/// Escalation steps per alarm, and the latest step in minutes after the alarm.
pub const MAX_STEPS: usize = 10;
pub const MAX_STEP_MINUTES: i64 = 1440;
/// What happens when none of the recipients is online.
pub const FALLBACKS: [&str; 3] = ["off", "targets", "all"];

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
    for (n, step) in plan_of(s, state).escalation.iter().enumerate().skip(state.escalated) {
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
        Claim::NotFound => Err((StatusCode::NOT_FOUND, i18n::en("err_alarm_gone"))),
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
    let who_entra =
        crate::entra::identity(&app, headers.get("x-notiflag-identity").and_then(|v| v.to_str().ok())).await;
    let visible = app.live.read().unwrap().iter().any(|i| {
        i.id == form.id && !hidden_for(i, &user, &computer) && {
            let person = app.directory.read().unwrap().users.get(&lower).cloned();
            let snapshot = app.entra.read().unwrap();
            let desk = crate::Desk {
                user: &lower,
                computer: &computer,
                person: person.as_ref(),
                entra: who_entra.as_ref(),
                snapshot: Some(&snapshot),
            };
            crate::visible_with(i, &desk, &app.teams.read().unwrap())
        }
    });
    if !visible {
        return Err((StatusCode::NOT_FOUND, i18n::en("err_alarm_gone")));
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
        Clear::NotFound => Err((StatusCode::NOT_FOUND, i18n::en("err_alarm_gone"))),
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
    /// Whose rule to use; without it, that of the user seen last at this computer.
    #[serde(default)]
    user: String,
}

/// User and computer as entered; without a user, the one seen last at this computer.
fn who_at(app: &App, user: &str, computer: &str) -> Result<(String, String), HttpError> {
    let computer = clean(computer, 64).replace('\n', "");
    let mut user = clean(user.rsplit('\\').next().unwrap_or(""), 64).replace('\n', "");
    if user.is_empty() && !computer.is_empty() {
        let last = { store::last_user(&app.db.lock().unwrap(), &computer.to_lowercase()) }.map_err(internal)?;
        user = last.map(|(user, _)| user.rsplit('\\').next().unwrap_or("").to_string()).unwrap_or_default();
    }
    Ok((user, computer))
}

#[derive(Deserialize)]
pub struct RuleQuery {
    #[serde(default)]
    user: String,
    #[serde(default)]
    computer: String,
}

/// Which rule applies to an alarm from this computer and user, and what it would do. Read only.
pub async fn which_rule(State(app): State<App>, headers: HeaderMap, Query(q): Query<RuleQuery>) -> Api {
    admin(&app, &headers)?;
    let (user, computer) = who_at(&app, &q.user, &q.computer)?;
    if user.is_empty() && computer.is_empty() {
        return Err(bad("err_computer_required"));
    }
    let s = app.settings.read().unwrap().clone();
    let (rule, account) = rule_for(&app, &user, &computer, None)?;
    let plan = plan_for(&s, rule.as_ref());
    Ok(Json(json!({
        "user": user, "computer": computer, "plan": plan,
        // Entra ID conditions cannot be checked without a proved account.
        "account_unknown": app.cfg.entra.is_some() && !account,
    })))
}

/// Raises a test alarm as if it came from `computer`, for trying the setup from the browser.
pub async fn raise_test(State(app): State<App>, headers: HeaderMap, Json(form): Json<TestRaise>) -> Api {
    let by = actor(&app, &headers)?;
    let (user, computer) = who_at(&app, &form.user, &form.computer)?;
    if computer.is_empty() {
        return Err(bad("err_computer_required"));
    }
    let known = { store::client_seen_since(&app.db.lock().unwrap(), &computer.to_lowercase(), now() - 30 * 86_400) }
        .map_err(internal)?;
    if !known {
        return Err(bad("err_unknown_computer"));
    }
    let s = app.settings.read().unwrap().clone();
    let (rule, _) = rule_for(&app, &user, &computer, None)?;
    let user = if user.is_empty() { by.clone() } else { user };
    let outcome =
        { raise_as(&app.db.lock().unwrap(), &s, rule.as_ref(), &user, &computer, Some(&by)) }.map_err(internal)?;
    match outcome {
        Outcome::Created(i) => {
            info!(by = %by, computer = %computer, id = %i.id, "test alarm raised from the web interface");
            refresh(&app);
            check_reach(&app);
            app.uplink_wake.notify_one();
            ok()
        }
        Outcome::Open => Err((StatusCode::CONFLICT, i18n::en("err_alarm_open"))),
        Outcome::Cooldown => Err((StatusCode::CONFLICT, i18n::en("err_alarm_cooldown"))),
        Outcome::Limited => Err((StatusCode::TOO_MANY_REQUESTS, i18n::en("err_alarm_limited"))),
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
fn widened(plan: &AlarmPlan, targets: &[String]) -> Option<Vec<String>> {
    if targets.is_empty() {
        return None;
    }
    match plan.fallback.as_str() {
        "all" => Some(Vec::new()),
        "targets" => Some(widen(targets, false, &plan.fallback_targets)).filter(|out| out.len() > targets.len()),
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
        if let Some(wider) = widened(&plan_of(s, state), &next_targets) {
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
    let mut changed = false;
    {
        let db = app.db.lock().unwrap();
        // Read under the lock: a group renamed in between would look as if it had no members.
        let s = app.settings.read().unwrap().clone();
        let teams = app.teams.read().unwrap().clone();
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
        let online = crate::reach::Online::load(&db).unwrap_or_else(|_| crate::reach::Online::of(Vec::new()));
        let dir = app.directory.read().unwrap();
        let snapshot = app.entra.read().unwrap();
        let desks = online.desks(&dir, &snapshot);
        for i in open {
            let state = i.alarm.clone().unwrap_or_default();
            let mut started = state.clone();
            // Someone else signed in there meanwhile: it is a terminal server after all.
            let origin = i.ext_key.as_deref().and_then(|k| k.split_once('/')).unwrap_or_default();
            started.shared_host |=
                desks.iter().any(|d| d.computer == origin.0 && !d.user.is_empty() && d.user != origin.1);
            // A session on a terminal server opened since then belongs to the same person.
            for computer in store::terminals_of(&db, origin.1, now() - ONLINE_SECONDS).unwrap_or_default() {
                if !started.own_sessions.contains(&computer) {
                    started.own_sessions.push(computer);
                }
            }
            let reaches = |targets: &[String]| {
                let probe = Incident { targets: targets.to_vec(), alarm: Some(started.clone()), ..i.clone() };
                desks.iter().any(|d| !hidden_for(&probe, d.user, d.computer) && crate::visible_with(&probe, d, &teams))
            };
            let t = now();
            let (mut targets, mut next) = (i.targets.clone(), started.clone());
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
    let device = clean(&form.device, 64).replace('\n', "");
    // Where the request came from, for the log (the server usually sits behind a proxy).
    let via = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .map(|v| clean(v, 100))
        .unwrap_or_else(|| "-".into());
    // Only desktops that have connected before: the client token alone, used from a script,
    // cannot raise alarms for invented computers.
    let lower = computer.to_lowercase();
    // One lock after the other: elsewhere `seen` is taken while the database is locked.
    let waiting = { app.seen.lock().unwrap().keys().any(|(c, _)| *c == lower) };
    let known =
        waiting || { store::client_seen_since(&app.db.lock().unwrap(), &lower, now() - crate::uplink::ACTIVE_WINDOW) }
            .map_err(internal)?;
    if !known {
        warn!(user = %user, computer = %computer, via = %via, "silent alarm from an unknown computer refused");
        return Err((StatusCode::FORBIDDEN, "Unknown computer".into()));
    }
    // Checking the account may ask Microsoft for new signing keys; an alarm does not wait for that.
    let token = headers.get("x-notiflag-identity").and_then(|v| v.to_str().ok());
    let account = tokio::time::timeout(ACCOUNT_TIMEOUT, crate::entra::identity(&app, token)).await.ok().flatten();
    // Whatever goes wrong with the rules, the alarm itself goes out.
    let rule = rule_for(&app, &user, &computer, account).map_or(None, |(rule, _)| rule);
    let outcome = { raise_from(&app.db.lock().unwrap(), &s, rule.as_ref(), &user, &computer, &device, None) }
        .map_err(internal)?;
    let result = match &outcome {
        Outcome::Created(i) => {
            let name = rule.as_ref().map_or("-", |r| r.name.as_str());
            warn!(user = %user, computer = %computer, device = %device, via = %via, id = %i.id, rule = %name, "SILENT ALARM raised");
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
        assert!(hidden_for(&i, "bob", "PC-07"), "silent on the computer where it was raised");
        assert!(!hidden_for(&i, "anna", "PC-070"), "other computers see it");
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
        let Outcome::Created(drill) = raise_as(&conn, &s, None, "anna", "pc-07", Some("anna")).unwrap() else {
            panic!()
        };
        assert!(drill.title.starts_with("TEST ALARM – "));
        assert!(drill.alarm.as_ref().unwrap().test);
        // A real alarm from the same desktop while the test is open: the test ends, the alarm is raised.
        let Outcome::Created(real) = raise(&conn, &s, "anna", "pc-07").unwrap() else { panic!("real alarm held up") };
        assert!(!real.alarm.as_ref().unwrap().test);
        assert_eq!(store::incident(&conn, &drill.id).unwrap().unwrap().status, "resolved");
        // A test while a real alarm is open changes nothing.
        assert_eq!(raise_as(&conn, &s, None, "anna", "pc-07", Some("anna")).unwrap(), Outcome::Open);
        // Tests do not use up the burst limit for real alarms.
        let mut n = 0;
        while matches!(raise_as(&conn, &s, None, "u", &format!("t-{n}"), Some("u")).unwrap(), Outcome::Created(_)) {
            n += 1;
        }
        assert_eq!(raise_as(&conn, &s, None, "u", "t-99", Some("u")).unwrap(), Outcome::Limited);
        assert!(matches!(raise(&conn, &s, "u", "pc-99").unwrap(), Outcome::Created(_)));
        // In a drill nobody waits for the cooldown, neither after a real alarm nor after a test.
        let conn = store::open(":memory:").unwrap();
        let Outcome::Created(real) = raise(&conn, &s, "anna", "pc-07").unwrap() else { panic!() };
        store::resolve_incident(&conn, &real.id, "maier").unwrap();
        assert_eq!(raise(&conn, &s, "anna", "pc-07").unwrap(), Outcome::Cooldown);
        for _ in 0..2 {
            let Outcome::Created(drill) = raise_as(&conn, &s, None, "anna", "pc-07", Some("anna")).unwrap() else {
                panic!("test alarm held up")
            };
            store::resolve_incident(&conn, &drill.id, "maier").unwrap();
        }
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

    // ---- rules and terminal servers

    fn rule(name: &str, sources: &[&str]) -> AlarmRule {
        AlarmRule {
            id: name.to_lowercase(),
            name: name.into(),
            enabled: true,
            sources: sources.iter().map(|t| t.to_string()).collect(),
            targets: vec![format!("team:{name}")],
            ..Default::default()
        }
    }
    fn picked(rules: &[AlarmRule], desk: &Desk, teams: &[store::Team]) -> String {
        pick_rule(rules, desk, teams).map(|r| r.name.clone()).unwrap_or_else(|| "-".into())
    }
    fn seen(conn: &rusqlite::Connection, computer: &str, user: &str, at: i64, oid: &str) {
        let c = store::SeenClient {
            computer: computer.into(),
            user: user.into(),
            version: "0.10".into(),
            seen: at,
            entra_oid: oid.into(),
            ..Default::default()
        };
        store::record_clients(conn, &[c]).unwrap();
    }

    #[test]
    fn first_enabled_rule_that_fits_wins() {
        let desk = Desk { user: "anna", computer: "PC-FIN-07", ..Desk::default() };
        let mut rules = [rule("Finance", &["host:PC-FIN-*"]), rule("All", &["host:*"])];
        assert_eq!(picked(&rules, &desk, &[]), "Finance");
        assert_eq!(picked(&rules, &Desk { computer: "PC-IT-1", ..desk }, &[]), "All");
        rules.reverse();
        assert_eq!(picked(&rules, &desk, &[]), "All", "the order decides");
        rules[0].enabled = false;
        assert_eq!(picked(&rules, &desk, &[]), "Finance", "switched off rules are skipped");
        rules[1].enabled = false;
        assert_eq!(picked(&rules, &desk, &[]), "-");
        assert_eq!(picked(&[rule("Nobody", &[])], &desk, &[]), "-", "no source is nobody, not everyone");
    }

    #[test]
    fn rules_match_directory_entra_and_notification_groups() {
        let person = crate::ad::Person {
            dn: "CN=Anna,OU=Sales,DC=corp".into(),
            groups: ["cn=works council,dc=corp".to_string()].into(),
            ..Default::default()
        };
        let mut snapshot = crate::entra::Snapshot::default();
        snapshot.members.insert("entra-group:g1".into(), ["o1".to_string()].into());
        let account = Verified { oid: "o1".into() };
        let teams =
            [store::Team { id: "1".into(), name: "Front".into(), targets: vec!["host:TS-*".into()], shared: false }];
        // On a terminal server the computer is the same for everybody: the user decides.
        let nobody = Desk { user: "anna", computer: "TS-01", snapshot: Some(&snapshot), ..Desk::default() };
        let anna = Desk { person: Some(&person), ..nobody };
        let council = rule("Council", &["group:CN=Works Council,DC=corp"]);
        assert_eq!(picked(std::slice::from_ref(&council), &anna, &[]), "Council");
        assert_eq!(picked(&[council], &nobody, &[]), "-");
        assert_eq!(picked(&[rule("Sales", &["ou:OU=Sales,DC=corp"])], &anna, &[]), "Sales");
        assert_eq!(picked(&[rule("Anna", &["user:anna"])], &anna, &[]), "Anna");
        assert_eq!(picked(&[rule("Front", &["team:front"])], &nobody, &teams), "Front");
        let entra = rule("Entra", &["entra-group:g1"]);
        assert_eq!(picked(std::slice::from_ref(&entra), &Desk { entra: Some(&account), ..nobody }, &[]), "Entra");
        assert_eq!(picked(&[entra], &nobody, &[]), "-", "without a proved account the condition does not hold");
    }

    #[test]
    fn rules_take_what_they_lack_from_the_settings() {
        let step = store::EscalationStep { minutes: 3, all: true, targets: vec![] };
        let s = store::Settings {
            alarm_fallback: "targets".into(),
            alarm_fallback_targets: vec!["team:Facilities".into()],
            alarm_escalation: vec![step],
            ..settings()
        };
        let standard = plan_for(&s, None);
        assert_eq!((standard.rule.as_str(), &standard.targets), ("", &s.alarm_targets));
        let plain = plan_for(&s, Some(&rule("Council", &["host:*"])));
        assert_eq!(plain.targets, ["team:Council"]);
        assert_eq!(plain.escalation, s.alarm_escalation);
        assert_eq!((plain.fallback.as_str(), &plain.fallback_targets), ("targets", &s.alarm_fallback_targets));
        let own = AlarmRule { escalation: Some(vec![]), fallback: Some("off".into()), ..rule("Council", &["host:*"]) };
        let own = plan_for(&s, Some(&own));
        assert!(own.escalation.is_empty() && own.fallback == "off" && own.fallback_targets.is_empty());
    }

    #[test]
    fn open_alarms_keep_the_rule_they_were_raised_under() {
        let conn = store::open(":memory:").unwrap();
        let mut s = settings();
        let council = AlarmRule {
            escalation: Some(vec![store::EscalationStep { minutes: 2, all: false, targets: vec!["team:Boss".into()] }]),
            fallback: Some("off".into()),
            title: Some("Help for {user}".into()),
            ..rule("Council", &["host:*"])
        };
        let Outcome::Created(i) = raise_as(&conn, &s, Some(&council), "anna", "pc-07", None).unwrap() else { panic!() };
        assert_eq!((i.title.as_str(), &i.targets), ("Help for anna", &council.targets));
        // The rule is deleted and the standard settings would send the alarm to everyone.
        s.alarm_fallback = "all".into();
        let stored = store::incident(&conn, &i.id).unwrap().unwrap();
        let state = stored.alarm.unwrap();
        assert_eq!(state.plan.as_ref().unwrap().rule, "Council");
        let (targets, next) = plan_escalation(&s, &stored.targets, &state, 0, 120).unwrap();
        assert_eq!(targets, ["team:Council", "team:Boss"]);
        let (same, unseen) = plan_reach(&s, &targets, &next, 130, |_| false).unwrap();
        assert_eq!(same, targets, "no fallback for this rule");
        assert!(unseen.unseen && !unseen.fallback);
        // Claiming keeps the plan.
        assert_eq!(claim(&conn, &i.id, "maier (PC-1)").unwrap(), Claim::Done);
        assert!(store::incident(&conn, &i.id).unwrap().unwrap().alarm.unwrap().plan.is_some());
    }

    #[test]
    fn settings_and_alarms_from_before_rules_still_load() {
        // Settings of 0.10 carry the rules; they are moved out when the database is opened.
        let mut old = json!(settings());
        old.as_object_mut().unwrap().insert("alarm_rules".into(), json!([rule("A", &["host:*"])]));
        let s: store::Settings = serde_json::from_value(old).unwrap();
        let state: store::AlarmState = serde_json::from_str(r#"{"fallback":false,"events":[],"escalated":0}"#).unwrap();
        assert!(state.plan.is_none() && !state.shared_host);
        assert_eq!(plan_of(&s, &state), plan_for(&s, None));
    }

    #[test]
    fn rules_are_checked_when_saved() {
        let check = |mut r: AlarmRule| tidy_rule(&mut r).map(|_| r).map_err(|(_, text)| text);
        let fine = check(AlarmRule { title: Some("  ".into()), tags: vec!["Nord".into()], ..rule(" A ", &["host:*"]) })
            .unwrap();
        assert_eq!((fine.name.as_str(), fine.title, fine.tags), ("A", None, vec!["nord".to_string()]));
        assert_eq!(check(rule("A", &[])).unwrap_err(), i18n::en("err_alarm_rule_sources"));
        assert_eq!(check(rule(" ", &["host:*"])).unwrap_err(), i18n::en("err_alarm_rule_name"));
        assert_eq!(check(rule("A", &["customer:Acme"])).unwrap_err(), i18n::en("err_target_kind"));
        let tagged = AlarmRule { tags: vec!["not ok".into()], ..rule("A", &["host:*"]) };
        assert_eq!(check(tagged).unwrap_err(), i18n::en("err_rule_tag"));
    }

    #[test]
    fn notification_groups_in_use_are_found_and_renamed() {
        let mut s = settings();
        let mut rules = vec![rule("Council", &["team:Front"])];
        let mut monitoring =
            vec![store::Rule { pattern: "mail*".into(), targets: vec!["team:Desk".into()], ..Default::default() }];
        assert_eq!(team_used(&s, &rules, &monitoring, "front"), Some(Place::Rule("Council".into())));
        assert_eq!(team_used(&s, &rules, &monitoring, "desk"), Some(Place::Monitoring("mail*".into())));
        assert_eq!(team_used(&s, &rules, &monitoring, "Other"), None);
        assert!(rename_team_in_rules(&mut rules, "Front", "Reception"));
        assert_eq!(rules[0].sources, ["team:Reception"]);
        assert!(!rename_team_in_rules(&mut rules, "Front", "X"));
        assert!(rename_team_in_monitoring(&mut monitoring, "DESK", "Service desk"));
        assert_eq!(monitoring[0].targets, ["team:Service desk"]);
        s.alarm_fallback_targets = vec!["team:Reception".into()];
        assert_eq!(team_used(&s, &rules, &monitoring, "Reception"), Some(Place::Settings));
        assert!(rename_team(&mut s, "reception", "Lobby"));
        assert_eq!(s.alarm_fallback_targets, ["team:Lobby"]);
        // Admin recipients of the message for an unreachable server.
        s.offline_admin_recipients = vec!["team:On call".into()];
        assert_eq!(team_used(&s, &rules, &monitoring, "on call"), Some(Place::Offline));
        assert!(rename_team(&mut s, "On call", "Standby"));
        assert_eq!(s.offline_admin_recipients, ["team:Standby"]);
    }

    #[test]
    fn groups_in_integrations_and_open_messages_are_found() {
        let integration = |targets: &[&str]| store::Integration {
            id: "i".into(),
            name: "Zabbix".into(),
            unmatched: "publish".into(),
            delay_seconds: 0,
            targets: targets.iter().map(|t| t.to_string()).collect(),
            created_at: 0,
            last_seen: None,
            events: 0,
        };
        let conn = store::open(":memory:").unwrap();
        let step = store::EscalationStep { minutes: 2, all: false, targets: vec!["team:Boss".into()] };
        let council = AlarmRule { escalation: Some(vec![step]), ..rule("Council", &["host:*"]) };
        let Outcome::Created(i) = raise_as(&conn, &settings(), Some(&council), "anna", "pc-07", None).unwrap() else {
            panic!()
        };
        let used = |name: &str| team_used_now(&[integration(&["team:Desk"])], std::slice::from_ref(&*i), name);
        assert_eq!(used("DESK"), Some(Place::Integration("Zabbix".into())));
        assert_eq!(used("council"), Some(Place::Message(i.title.clone())));
        assert_eq!(used("boss"), Some(Place::Message(i.title.clone())), "a step still to come");
        assert_eq!(used("Other"), None);
        // Names nobody has any more; no recipients at all means everyone and is fine.
        let teams = [store::Team { id: "1".into(), name: "Desk".into(), targets: vec![], shared: false }];
        assert_eq!(missing_teams(&integration(&["team:DESK", "team:Gone", "host:PC-1"]), &teams), ["Gone"]);
        assert!(missing_teams(&integration(&[]), &teams).is_empty());
    }

    /// Colleagues on the same terminal server see the alarm; the one who raised it nowhere.
    #[test]
    fn terminal_servers_hide_the_alarm_from_the_user_only() {
        let conn = store::open(":memory:").unwrap();
        seen(&conn, "ts-01", "CORP\\Anna", now(), "o1");
        seen(&conn, "ts-01", "CORP\\Bob", now(), "o2");
        assert_eq!(store::sessions(&conn, now() - ONLINE_SECONDS).unwrap().len(), 2);
        assert_eq!(store::count_computers(&conn, 0).unwrap(), 1, "still one computer for the license");
        let Outcome::Created(i) = raise(&conn, &settings(), "Anna", "TS-01").unwrap() else { panic!() };
        assert!(i.alarm.as_ref().unwrap().shared_host);
        assert!(hidden_for(&i, "CORP\\anna", "TS-01"));
        assert!(hidden_for(&i, "anna", "PC-07"), "her own PC in front of the session");
        assert!(!hidden_for(&i, "bob", "TS-01"));
        // Each session keeps its own account, for clients that do not send it with the alarm.
        assert_eq!(store::session_account(&conn, "ts-01", "ANNA").unwrap().as_deref(), Some("o1"));
        assert_eq!(store::session_account(&conn, "ts-01", "bob").unwrap().as_deref(), Some("o2"));
        assert_eq!(store::session_account(&conn, "ts-01", "eve").unwrap(), None, "never somebody else's");
    }

    #[test]
    fn a_remote_session_names_the_computer_in_front_and_stays_silent_there() {
        let conn = store::open(":memory:").unwrap();
        let terminal = |computer: &str, user: &str| {
            let contact = store::SeenClient {
                computer: computer.into(),
                user: user.into(),
                version: "0.14".into(),
                seen: now(),
                entra_oid: String::new(),
                terminal: Some(true),
            };
            store::record_clients(&conn, &[contact]).unwrap();
        };
        let from = |user: &str, computer: &str, device: &str| match raise_from(
            &conn,
            &settings(),
            None,
            user,
            computer,
            device,
            None,
        )
        .unwrap()
        {
            Outcome::Created(i) => i,
            other => panic!("{other:?}"),
        };
        // Alone on a terminal server, with another account than on the laptop in front of it.
        terminal("ts-01", "adm-anna");
        let i = from("adm-anna", "TS-01", "Laptop-7");
        assert_eq!(i.title, "Help needed: adm-anna at LAPTOP-7 (via TS-01)");
        assert!(hidden_for(&i, "anna", "LAPTOP-7") && hidden_for(&i, "adm-anna", "PC-07"));
        assert!(!hidden_for(&i, "bob", "TS-01") && !hidden_for(&i, "bob", "PC-08"));
        // The PC got the keys: silent in the session of the same user, seen by the others there.
        terminal("ts-01", "carla");
        let i = from("carla", "PC-09", "");
        assert_eq!(i.title, "Help needed: carla at PC-09");
        assert!(hidden_for(&i, "carla", "PC-09") && hidden_for(&i, "CORP\\Carla", "TS-01"));
        assert!(!hidden_for(&i, "adm-anna", "TS-01"));
        assert!(!hidden_for(&i, "carla", "PC-10"), "a colleague with the same account");
        // From one terminal server to the next: named, but the colleagues on the first one see it.
        terminal("ts-02", "dora");
        let i = from("dora", "TS-02", "TS-01");
        assert!(i.title.ends_with("at TS-01 (via TS-02)"));
        assert!(!hidden_for(&i, "carla", "TS-01") && hidden_for(&i, "dora", "TS-01"));
        // The same name twice says nothing new.
        assert!(from("emil", "PC-11", "pc-11").title.ends_with("at PC-11"));
    }

    #[test]
    fn a_pc_stays_silent_as_a_whole() {
        let conn = store::open(":memory:").unwrap();
        seen(&conn, "pc-07", "carla", now() - ONLINE_SECONDS - 10, "");
        seen(&conn, "pc-07", "anna", now(), "");
        let Outcome::Created(i) = raise(&conn, &settings(), "anna", "pc-07").unwrap() else { panic!() };
        assert!(!i.alarm.as_ref().unwrap().shared_host, "who signed out before does not count");
        assert!(hidden_for(&i, "carla", "PC-07") && !hidden_for(&i, "anna", "PC-08"));
    }
}
