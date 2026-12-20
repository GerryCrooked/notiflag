//! The message the desktop shows on its own when it cannot reach the server.
//!
//! The server sends the settings with every answer (`display.offline`); the client keeps them in
//! `offline.json`, so the message also appears after a restart while the server is away. Only
//! the settings are kept, never messages: an old outage shown again after a restart could be wrong.
//!
//! Everything here is plain logic without Windows calls, so it is tested on any system.

use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::io::Read;
use std::{
    fs,
    io::Write,
    net::{TcpStream, ToSocketAddrs},
    path::Path,
    sync::{mpsc, Arc},
    thread,
    time::{Duration, Instant},
};

/// Ids of the messages the client makes up itself; never sent to the server.
pub const USERS_ID: &str = "__offline__";
pub const ADMINS_ID: &str = "__offline_admin__";
/// Each cross-check target gets this long to answer.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(3);
/// While the server is away, the targets are checked at most this often.
pub const CHECK_EVERY: Duration = Duration::from_secs(30);
const MAX_CHECKS: usize = 5;

/// The settings as the server sends them. Missing (older servers): off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offline {
    pub enabled: bool,
    pub after_value: u64,
    /// `minutes` or `attempts`.
    pub after_unit: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub checks: Vec<Check>,
    /// This desktop is one of the admin recipients (decided by the server).
    pub admin: bool,
    /// The server cannot tell yet (directory not read after its start): keep the previous answer.
    #[serde(skip_serializing)]
    pub admin_pending: bool,
    pub admin_title: String,
    pub admin_message: String,
}

impl Default for Offline {
    fn default() -> Self {
        Self {
            enabled: false,
            after_value: 3,
            after_unit: "minutes".into(),
            severity: "warning".into(),
            title: String::new(),
            message: String::new(),
            checks: Vec::new(),
            admin: false,
            admin_pending: false,
            admin_title: String::new(),
            admin_message: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Check {
    pub name: String,
    pub target: String,
}

impl Offline {
    /// The same limits as on the server, in case the file was edited by hand.
    pub fn normalized(mut self) -> Self {
        if self.after_unit != "attempts" {
            self.after_unit = "minutes".into();
        }
        self.after_value = if self.attempts() { self.after_value.clamp(2, 100) } else { self.after_value.clamp(1, 60) };
        if !["info", "warning", "error"].contains(&self.severity.as_str()) {
            self.severity = "warning".into();
        }
        self.checks.retain(|c| !c.target.trim().is_empty());
        self.checks.truncate(MAX_CHECKS);
        if !self.admin {
            self.admin_title.clear();
            self.admin_message.clear();
        }
        self
    }

    /// The settings from a new answer; while the server cannot tell who is an admin yet, the
    /// previous answer stays.
    pub fn merged(mut self, previous: &Offline) -> Self {
        if self.admin_pending {
            self.admin = previous.admin;
            self.admin_title = previous.admin_title.clone();
            self.admin_message = previous.admin_message.clone();
            self.admin_pending = false;
        }
        self
    }

    fn attempts(&self) -> bool {
        self.after_unit == "attempts"
    }
}

/// What `offline.json` holds: the settings, and how the bar looks (position, size, labels in
/// the language of the organisation), so the message looks right before the server ever answered.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub offline: Offline,
    pub display: Option<serde_json::Value>,
}

/// Reads the file. Missing: `Ok(None)`. Damaged: `Err` with the reason, for the log; the client
/// then carries on as if there were no file.
pub fn load(path: &Path) -> Result<Option<Saved>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let saved: Saved = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(Some(Saved { offline: saved.offline.normalized(), ..saved }))
}

/// Keeps the settings when they changed: written next to the file and then renamed, so a crash
/// leaves the old file or the new one. Switched off: the file is removed, nothing stays behind.
/// Returns whether something was written or removed.
pub fn store(path: &Path, saved: &Saved) -> std::io::Result<bool> {
    if !saved.offline.enabled {
        return match fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        };
    }
    let text = serde_json::to_string_pretty(saved).map_err(std::io::Error::other)?;
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("json.part");
    fs::File::create(&part)?.write_all(text.as_bytes())?;
    fs::rename(&part, path)?;
    Ok(true)
}

/// Seconds from the first failed attempt to the n-th, as the client waits between attempts:
/// 5 s after the first failure, 10 s after the second, … at most 60 s. (The web interface shows
/// the same.) Each attempt itself can take longer when the network swallows it.
pub fn wait_after(failures: u64) -> Duration {
    Duration::from_secs((failures.max(1) * 5).min(60))
}

/// The time until the n-th attempt; the web interface computes the same for its hint.
#[cfg(test)]
pub fn seconds_until_attempt(n: u64) -> u64 {
    (1..n).map(|i| wait_after(i).as_secs()).sum()
}

/// What the cross-check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every target answers: only the server is away.
    ServerOnly,
    /// At least one target does not answer: the network is down.
    Network,
}

/// What to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Nothing,
    Users,
    Admins,
}

/// The rule from the settings: without targets everyone gets the message; with targets only
/// when one of them is out of reach too. When all of them answer, only admins get their message.
/// Until the first check is done, nothing is shown (it takes three seconds at most).
pub fn decide(cfg: &Offline, due: bool, verdict: Option<Verdict>) -> Show {
    if !cfg.enabled || !due {
        return Show::Nothing;
    }
    if cfg.checks.is_empty() {
        return Show::Users;
    }
    match verdict {
        None => Show::Nothing,
        Some(Verdict::Network) => Show::Users,
        Some(Verdict::ServerOnly) if cfg.admin => Show::Admins,
        Some(Verdict::ServerOnly) => Show::Nothing,
    }
}

/// Counts failed attempts and time without the server. Reset by every answer.
#[derive(Debug)]
pub struct Tracker {
    started: Instant,
    /// The server answered at least once since the client started.
    reached: bool,
    failures: u64,
    first_failure: Option<Instant>,
    /// Local time of the first failed attempt, HH:MM, for `{since}`.
    since: String,
    /// Cross-check: last result, per target, and when it was made.
    results: Option<Vec<bool>>,
    checked: Option<Instant>,
}

impl Tracker {
    pub fn new(now: Instant) -> Self {
        Self {
            started: now,
            reached: false,
            failures: 0,
            first_failure: None,
            since: String::new(),
            results: None,
            checked: None,
        }
    }

    pub fn failed(&mut self, now: Instant, clock: &str) {
        self.failures += 1;
        if self.first_failure.is_none() {
            self.first_failure = Some(now);
            self.since = clock.to_string();
        }
    }

    pub fn answered(&mut self) {
        self.reached = true;
        self.failures = 0;
        self.first_failure = None;
        self.since.clear();
        self.results = None;
        self.checked = None;
    }

    pub fn failures(&self) -> u64 {
        self.failures
    }

    pub fn since(&self) -> &str {
        &self.since
    }

    /// Whether the threshold is reached: attempts count failed attempts; minutes count from the
    /// first failed attempt, or from the start of the client when it never reached the server.
    pub fn due(&self, cfg: &Offline, now: Instant) -> bool {
        if !cfg.enabled || self.failures == 0 {
            return false;
        }
        if cfg.attempts() {
            return self.failures >= cfg.after_value;
        }
        let from = if self.reached { self.first_failure.unwrap_or(now) } else { self.started };
        now.saturating_duration_since(from) >= Duration::from_secs(cfg.after_value * 60)
    }

    /// Whether the targets should be checked now.
    pub fn check_now(&self, cfg: &Offline, now: Instant) -> bool {
        !cfg.checks.is_empty()
            && self.due(cfg, now)
            && self.checked.is_none_or(|at| now.duration_since(at) >= CHECK_EVERY)
    }

    /// Keeps a check result; returns true when it differs from the one before (for the log).
    pub fn checked(&mut self, now: Instant, results: Vec<bool>) -> bool {
        self.checked = Some(now);
        let changed = self.results.as_ref() != Some(&results);
        self.results = Some(results);
        changed
    }

    pub fn verdict(&self) -> Option<Verdict> {
        self.results.as_ref().map(|r| if r.iter().all(|ok| *ok) { Verdict::ServerOnly } else { Verdict::Network })
    }

    pub fn show(&self, cfg: &Offline, now: Instant) -> Show {
        decide(cfg, self.due(cfg, now), self.verdict())
    }
}

/// One log line for a check result: names and reachable / not reachable.
pub fn describe(checks: &[Check], results: &[bool]) -> String {
    checks
        .iter()
        .zip(results)
        .map(|(c, ok)| format!("{}: {}", c.name, if *ok { "reachable" } else { "not reachable" }))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Title and text with `{since}` filled in.
pub fn texts(cfg: &Offline, show: Show, since: &str) -> (String, String) {
    let (title, message) = match show {
        Show::Admins => (&cfg.admin_title, &cfg.admin_message),
        _ => (&cfg.title, &cfg.message),
    };
    (title.replace("{since}", since), message.replace("{since}", since))
}

/// A TCP target (`host:port`) answers when a connection opens within the time.
pub fn tcp_reachable(target: &str, timeout: Duration) -> bool {
    let Ok(addrs) = target.to_socket_addrs() else { return false };
    addrs.into_iter().any(|addr| TcpStream::connect_timeout(&addr, timeout).is_ok())
}

/// A web address without TLS answers when anything comes back. (https goes through the
/// HTTP client of the program, see `run_checks`.)
pub fn is_url(target: &str) -> bool {
    let t = target.to_ascii_lowercase();
    t.starts_with("http://") || t.starts_with("https://")
}

/// Checks all targets at once; each one that has not answered within `CHECK_TIMEOUT` (plus a
/// little for name lookups) counts as out of reach. `http` checks web addresses.
pub fn run_checks(checks: &[Check], http: Arc<dyn Fn(&str) -> bool + Send + Sync>) -> Vec<bool> {
    let (tx, rx) = mpsc::channel();
    for (n, c) in checks.iter().enumerate() {
        let (tx, target, http) = (tx.clone(), c.target.clone(), http.clone());
        thread::spawn(move || {
            let ok = if is_url(&target) { http(&target) } else { tcp_reachable(&target, CHECK_TIMEOUT) };
            let _ = tx.send((n, ok));
        });
    }
    drop(tx);
    let mut results = vec![false; checks.len()];
    let deadline = Instant::now() + CHECK_TIMEOUT + Duration::from_millis(500);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok((n, ok)) => results[n] = ok,
            Err(_) => break,
        }
    }
    results
}

/// For tests: a plain HTTP request without TLS; any answer counts.
#[cfg(test)]
pub fn plain_http_reachable(url: &str, timeout: Duration) -> bool {
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let target = if host.contains(':') && !host.ends_with(']') { host.to_string() } else { format!("{host}:80") };
    let Ok(addrs) = target.to_socket_addrs() else { return false };
    for addr in addrs {
        if let Ok(mut s) = TcpStream::connect_timeout(&addr, timeout) {
            let _ = s.set_read_timeout(Some(timeout));
            let _ = s.set_write_timeout(Some(timeout));
            let request = format!("HEAD / HTTP/1.0\r\nHost: {host}\r\n\r\n");
            let mut first = [0u8; 5];
            if s.write_all(request.as_bytes()).is_ok() && s.read_exact(&mut first).is_ok() {
                return &first == b"HTTP/";
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn on(value: u64, unit: &str) -> Offline {
        Offline { enabled: true, after_value: value, after_unit: unit.into(), ..Offline::default() }
    }

    fn check(name: &str, target: &str) -> Check {
        Check { name: name.into(), target: target.into() }
    }

    #[test]
    fn older_servers_and_odd_values() {
        let s: Saved = serde_json::from_str("{}").unwrap();
        assert!(!s.offline.enabled, "no block: off, as before");
        let o: Offline = serde_json::from_str(
            r#"{"enabled":true,"after_value":500,"after_unit":"attempts","severity":"alarm","new_field":1}"#,
        )
        .unwrap();
        let o = o.normalized();
        assert_eq!((o.after_value, o.severity.as_str()), (100, "warning"));
        let o = Offline { after_value: 0, after_unit: "hours".into(), ..Offline::default() }.normalized();
        assert_eq!((o.after_value, o.after_unit.as_str()), (1, "minutes"));
        let o =
            Offline { checks: vec![check("a", "a:1"); 7], admin_title: "x".into(), ..Offline::default() }.normalized();
        assert_eq!((o.checks.len(), o.admin_title.as_str()), (5, ""), "at most 5 targets; admin texts only for admins");
    }

    #[test]
    fn admin_answer_kept_while_the_server_cannot_tell() {
        let before = Offline { admin: true, admin_title: "A".into(), admin_message: "B".into(), ..on(1, "minutes") };
        let pending: Offline = serde_json::from_str(r#"{"enabled":true,"admin":false,"admin_pending":true}"#).unwrap();
        let now = pending.merged(&before);
        assert_eq!((now.admin, now.admin_title.as_str(), now.admin_pending), (true, "A", false));
        let sure: Offline = serde_json::from_str(r#"{"enabled":true,"admin":false}"#).unwrap();
        assert!(!sure.merged(&before).admin, "a sure answer replaces the previous one");
        assert!(!serde_json::to_string(&now).unwrap().contains("admin_pending"), "not kept on disk");
    }

    #[test]
    fn waiting_between_attempts() {
        assert_eq!([1, 2, 12, 13, 100].map(|n| wait_after(n).as_secs()), [5, 10, 60, 60, 60]);
        assert_eq!(seconds_until_attempt(1), 0);
        assert_eq!(seconds_until_attempt(2), 5);
        assert_eq!(seconds_until_attempt(5), 5 + 10 + 15 + 20);
        assert_eq!(seconds_until_attempt(14), 390 + 60);
    }

    #[test]
    fn attempts_threshold_and_reset() {
        let t0 = Instant::now();
        let cfg = on(3, "attempts");
        let mut t = Tracker::new(t0);
        t.answered();
        t.failed(t0, "09:41");
        t.failed(t0, "09:42");
        assert!(!t.due(&cfg, t0));
        t.failed(t0, "09:43");
        assert!(t.due(&cfg, t0));
        assert_eq!(t.since(), "09:41", "time of the first failed attempt");
        assert!(!t.due(&Offline { enabled: false, ..cfg.clone() }, t0), "switched off: never");
        t.answered();
        assert!(!t.due(&cfg, t0));
        assert_eq!((t.failures(), t.since()), (0, ""));
    }

    #[test]
    fn minutes_from_first_failure_or_start() {
        let t0 = Instant::now();
        let cfg = on(2, "minutes");
        // Reached the server before: counted from the first failed attempt.
        let mut t = Tracker::new(t0);
        t.answered();
        let fail = t0 + Duration::from_secs(600);
        t.failed(fail, "10:00");
        assert!(!t.due(&cfg, fail + Duration::from_secs(119)));
        assert!(t.due(&cfg, fail + Duration::from_secs(120)));
        t.answered();
        assert!(!t.due(&cfg, fail + Duration::from_secs(500)), "an answer resets");
        // Never reached since the start (restart while the server is away): counted from the start.
        let mut t = Tracker::new(t0);
        t.failed(t0 + Duration::from_secs(50), "08:01");
        assert!(!t.due(&cfg, t0 + Duration::from_secs(119)));
        assert!(t.due(&cfg, t0 + Duration::from_secs(120)));
        // No failed attempt yet (the first request still waits): not due.
        let t = Tracker::new(t0);
        assert!(!t.due(&cfg, t0 + Duration::from_secs(3600)));
    }

    #[test]
    fn verdict_table() {
        let none = on(1, "minutes");
        let with = Offline { checks: vec![check("DC", "dc:445"), check("Internet", "https://x")], ..none.clone() };
        let admin = Offline { admin: true, ..with.clone() };
        // Not reachable, no targets: everyone.
        assert_eq!(decide(&none, true, None), Show::Users);
        // A target not reachable: network down, everyone.
        assert_eq!(decide(&with, true, Some(Verdict::Network)), Show::Users);
        assert_eq!(decide(&admin, true, Some(Verdict::Network)), Show::Users);
        // All reachable: only the server; admins get their message, others nothing new.
        assert_eq!(decide(&with, true, Some(Verdict::ServerOnly)), Show::Nothing);
        assert_eq!(decide(&admin, true, Some(Verdict::ServerOnly)), Show::Admins);
        // Before the threshold, before the first check, or switched off: nothing.
        assert_eq!(decide(&admin, false, Some(Verdict::Network)), Show::Nothing);
        assert_eq!(decide(&admin, true, None), Show::Nothing);
        assert_eq!(decide(&Offline { enabled: false, ..none }, true, None), Show::Nothing);
    }

    #[test]
    fn checks_in_the_tracker() {
        let t0 = Instant::now();
        let cfg = Offline {
            checks: vec![check("DC", "dc:445"), check("Web", "https://x")],
            admin: true,
            ..on(2, "attempts")
        };
        let mut t = Tracker::new(t0);
        t.failed(t0, "07:00");
        assert!(!t.check_now(&cfg, t0), "not before the threshold");
        t.failed(t0, "07:00");
        assert!(t.check_now(&cfg, t0));
        assert!(t.checked(t0, vec![true, true]), "first result is a change");
        assert_eq!(t.show(&cfg, t0), Show::Admins);
        assert!(!t.check_now(&cfg, t0 + Duration::from_secs(29)), "at most every 30 seconds");
        assert!(t.check_now(&cfg, t0 + CHECK_EVERY));
        assert!(!t.checked(t0 + CHECK_EVERY, vec![true, true]), "same result: no new log line");
        assert!(t.checked(t0 + CHECK_EVERY, vec![true, false]));
        assert_eq!(t.show(&cfg, t0 + CHECK_EVERY), Show::Users);
        assert_eq!(describe(&cfg.checks, &[true, false]), "DC: reachable, Web: not reachable");
        t.answered();
        assert_eq!((t.show(&cfg, t0), t.verdict()), (Show::Nothing, None), "the server is back: both gone");
    }

    #[test]
    fn since_in_texts() {
        let cfg = Offline {
            title: "Netz weg".into(),
            message: "Seit {since} keine Verbindung.".into(),
            admin_title: "Server {since}".into(),
            admin_message: "Bitte prüfen".into(),
            ..on(1, "minutes")
        };
        assert_eq!(texts(&cfg, Show::Users, "09:41"), ("Netz weg".into(), "Seit 09:41 keine Verbindung.".into()));
        assert_eq!(texts(&cfg, Show::Admins, "09:41").0, "Server 09:41");
    }

    #[test]
    fn file_read_write_damaged() {
        let dir = std::env::temp_dir().join(format!("notiflag-offline-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("offline.json");
        assert_eq!(load(&path), Ok(None), "no file yet");
        let saved = Saved {
            offline: Offline {
                checks: vec![check("DC", "dc01:445")],
                admin: true,
                admin_title: "A".into(),
                ..on(4, "minutes")
            },
            display: Some(serde_json::json!({"position": "bottom"})),
        };
        assert!(store(&path, &saved).unwrap(), "written");
        assert!(!store(&path, &saved).unwrap(), "unchanged: not written again");
        assert_eq!(load(&path).unwrap(), Some(saved.clone()));
        let changed = Saved { offline: Offline { after_value: 5, ..saved.offline.clone() }, ..saved.clone() };
        assert!(store(&path, &changed).unwrap());
        assert_eq!(load(&path).unwrap().unwrap().offline.after_value, 5);
        assert!(!dir.join("offline.json.part").exists());
        // Damaged: an error for the log, no panic.
        fs::write(&path, "{\"offline\": {\"enabled\": tru").unwrap();
        assert!(load(&path).is_err());
        fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
        assert!(load(&path).is_err());
        // Switched off: the file goes away.
        assert!(store(&path, &Saved::default()).unwrap());
        assert!(!path.exists());
        assert!(!store(&path, &Saved::default()).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn targets_are_checked_at_once() {
        let open = TcpListener::bind("127.0.0.1:0").unwrap();
        let open_addr = open.local_addr().unwrap().to_string();
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_addr = closed.local_addr().unwrap().to_string();
        drop(closed);
        // A small web server that answers 500: still reachable.
        let web = TcpListener::bind("127.0.0.1:0").unwrap();
        let web_url = format!("http://{}/", web.local_addr().unwrap());
        thread::spawn(move || {
            for mut s in web.incoming().flatten() {
                let mut buf = [0u8; 512];
                let _ = s.read(&mut buf);
                let _ = s.write_all(b"HTTP/1.0 500 Internal Server Error\r\n\r\n");
            }
        });
        let checks = vec![
            check("open", &open_addr),
            check("closed", &closed_addr),
            check("web", &web_url),
            check("no name", "does-not-exist.invalid:445"),
        ];
        let http: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|u: &str| plain_http_reachable(u, CHECK_TIMEOUT));
        let started = Instant::now();
        assert_eq!(run_checks(&checks, http), vec![true, false, true, false]);
        assert!(started.elapsed() < CHECK_TIMEOUT + Duration::from_secs(1));
    }
}
