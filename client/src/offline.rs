//! The message the desktop shows on its own when it cannot reach the server.
//!
//! The server sends the settings with every answer (`display.offline`); the client keeps them in
//! `offline.json`, so the message also appears after a restart while the server is away. Only
//! the settings are kept, never messages: an old outage shown again after a restart could be wrong.
//!
//! Once the server has been away long enough, the client looks for the cause from where it stands
//! (see [`cause`]): no network on this computer, name resolution, the local network, the internet,
//! or only the server. Each cause has its own text.
//!
//! Everything here is plain logic without Windows calls, so it is tested on any system.

use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::io::Read;
use std::{
    fs,
    io::Write,
    net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

/// Ids of the messages the client makes up itself; never sent to the server.
pub const USERS_ID: &str = "__offline__";
pub const ADMINS_ID: &str = "__offline_admin__";
/// Each cross-check target gets this long to answer.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(3);
/// While the server is away, the cause is looked for at most this often.
pub const CHECK_EVERY: Duration = Duration::from_secs(30);
const MAX_CHECKS: usize = 5;
/// So many networks in which the server was reached are kept.
const MAX_NETWORKS: usize = 20;

/// The settings as the server sends them. Missing (older servers): off.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offline {
    pub enabled: bool,
    pub after_value: u64,
    /// `minutes` or `attempts`.
    pub after_unit: String,
    pub severity: String,
    /// The text when the cause is unknown (no targets). Settings saved before the causes (never released) had only this one.
    pub title: String,
    pub message: String,
    /// Texts per cause; empty ones fall back to `title` / `message`.
    pub causes: Causes,
    pub checks: Vec<Check>,
    /// This desktop is one of the admin recipients (decided by the server).
    pub admin: bool,
    /// The server cannot tell yet (directory not read after its start): keep the previous answer.
    #[serde(skip_serializing)]
    pub admin_pending: bool,
    pub admin_title: String,
    pub admin_message: String,
    /// The user may hide the message until the server answers again.
    pub dismiss: bool,
    /// Show nothing in networks where the server was never reached, and "no network" only on
    /// computers that were connected by cable (see [`Place`]).
    pub quiet_away: bool,
    /// Causes switched off by the admin (their keys, see [`Cause::key`]).
    pub off: Vec<String>,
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
            causes: Causes::default(),
            checks: Vec::new(),
            admin: false,
            admin_pending: false,
            admin_title: String::new(),
            admin_message: String::new(),
            dismiss: true,
            quiet_away: true,
            off: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    pub title: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Causes {
    pub no_network: Text,
    pub dns: Text,
    pub local_network: Text,
    pub internet: Text,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Check {
    pub name: String,
    pub target: String,
    /// `local` or `external`; missing (settings saved before the causes): local.
    pub scope: String,
}

impl Check {
    pub fn external(&self) -> bool {
        self.scope == "external"
    }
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
        for c in &mut self.checks {
            if c.scope != "external" {
                c.scope = "local".into();
            }
        }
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
    pub place: Place,
}

/// A network as this computer sees it. Stays on this computer; never sent anywhere.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Net {
    pub key: String,
    /// Hardware address of the gateway, when Windows knows it: tells two networks with the same
    /// addresses apart (192.168.1.1 at the office and at home).
    pub gateway_mac: String,
}

impl Net {
    /// By gateway and DNS suffix; without a gateway (most VPNs) by the adapter.
    pub fn new(gateway: Option<IpAddr>, adapter: &str, suffix: &str, gateway_mac: String) -> Self {
        let suffix = suffix.trim().to_lowercase();
        let key = match gateway {
            Some(ip) => format!("gateway {ip} {suffix}"),
            None => format!("adapter {} {suffix}", adapter.to_lowercase()),
        };
        Net { key: key.trim_end().to_string(), gateway_mac }
    }

    fn same(&self, other: &Net) -> bool {
        self.key == other.key
            && (self.gateway_mac.is_empty() || other.gateway_mac.is_empty() || self.gateway_mac == other.gateway_mac)
    }
}

/// Where this computer reached the server so far. Only the network the connection really went
/// through counts: at home with a VPN that is the VPN, not the home network. So without the VPN
/// the computer knows it is somewhere else, and that nothing is broken.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// Most recent first.
    pub networks: Vec<Net>,
    /// A network cable was connected at the last contact; `None`: not known yet.
    pub wired: Option<bool>,
}

impl Place {
    /// The server answered through `net` (`None`: could not be told).
    pub fn learn(&mut self, net: Option<Net>, wired: Option<bool>) {
        if wired.is_some() {
            self.wired = wired;
        }
        let Some(mut net) = net else { return };
        if let Some(at) = self.networks.iter().position(|n| n.same(&net)) {
            let old = self.networks.remove(at);
            if net.gateway_mac.is_empty() {
                net.gateway_mac = old.gateway_mac;
            }
        }
        self.networks.insert(0, net);
        self.networks.truncate(MAX_NETWORKS);
    }

    /// Whether one of the networks connected now is one where the server was reached before.
    /// Nothing learned yet: yes, so a first outage is not missed.
    pub fn known(&self, now: &[Net]) -> bool {
        self.networks.is_empty() || now.iter().any(|n| self.networks.iter().any(|k| k.same(n)))
    }

    /// "No network" is what the user did, not an outage: the computer runs on battery, or was on
    /// Wi-Fi before (flight mode, left the building).
    pub fn mobile(&self, on_battery: bool) -> bool {
        on_battery || self.wired == Some(false)
    }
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
    let mut saved = Saved { offline: saved.offline.normalized(), ..saved };
    saved.place.networks.truncate(MAX_NETWORKS);
    Ok(Some(saved))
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

// ---- cause -----------------------------------------------------------------------------

/// What one cross-check target did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Reachable,
    /// Its name could not be resolved (or the lookup did not finish in time).
    NameFailed,
    /// Resolved (or an IP address), but nothing answered.
    Unreachable,
}

impl Outcome {
    fn text(self) -> &'static str {
        match self {
            Outcome::Reachable => "reachable",
            Outcome::NameFailed => "name not resolved",
            Outcome::Unreachable => "not reachable",
        }
    }
}

/// Why the server is out of reach, as far as this computer can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Windows has no connected network on this computer.
    NoNetwork,
    /// Addresses work, names do not.
    Dns,
    /// A local target does not answer.
    LocalNetwork,
    /// The local targets answer, none of the external ones does.
    Internet,
    /// Every target answers: only the server is away.
    ServerOnly,
    /// No targets entered: nothing to tell causes apart.
    Unknown,
}

impl Cause {
    pub fn key(self) -> &'static str {
        match self {
            Cause::NoNetwork => "no_network",
            Cause::Dns => "dns",
            Cause::LocalNetwork => "local_network",
            Cause::Internet => "internet",
            Cause::ServerOnly => "server_only",
            Cause::Unknown => "unknown",
        }
    }
}

/// The cause, first match wins: no network on this computer; names fail while addresses work
/// (needs at least one target given as an IP address – without one, a DNS problem is not
/// claimed); a local target out of reach; every external one out of reach (a single website may be
/// down on its own); else only the server.
pub fn cause(network_up: bool, checks: &[Check], outcomes: &[Outcome]) -> Cause {
    if !network_up {
        return Cause::NoNetwork;
    }
    if checks.is_empty() {
        return Cause::Unknown;
    }
    let results: Vec<(&Check, Outcome)> =
        checks.iter().zip(outcomes.iter().copied().chain(std::iter::repeat(Outcome::Unreachable))).collect();
    let by_address = |c: &Check| is_ip(&host_of(&c.target).0);
    if results.iter().any(|(c, o)| by_address(c) && *o == Outcome::Reachable)
        && results.iter().any(|(c, o)| !by_address(c) && *o == Outcome::NameFailed)
    {
        return Cause::Dns;
    }
    if results.iter().any(|(c, o)| !c.external() && *o != Outcome::Reachable) {
        return Cause::LocalNetwork;
    }
    let mut external = results.iter().filter(|(c, _)| c.external()).peekable();
    if external.peek().is_some() && external.all(|(_, o)| *o != Outcome::Reachable) {
        return Cause::Internet;
    }
    Cause::ServerOnly
}

/// A usable address of a network adapter: not loopback, not self-assigned (169.254.x.x, fe80::),
/// not unspecified. Windows gives such addresses to adapters without a working network.
pub fn usable_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified(),
        IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified() && (v6.segments()[0] & 0xffc0) != 0xfe80,
    }
}

/// What to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Nothing,
    Users(Cause),
    Admins,
}

/// Who sees what: every cause but "only the server" goes to everyone at this computer; that one
/// only to admin recipients. Before the threshold, before the first look for the cause (a few
/// seconds at most), and for causes the admin switched off: nothing.
pub fn decide(cfg: &Offline, due: bool, cause: Option<Cause>) -> Show {
    if !cfg.enabled || !due || cause.is_some_and(|c| cfg.off.iter().any(|off| off == c.key())) {
        return Show::Nothing;
    }
    match cause {
        None => Show::Nothing,
        Some(Cause::ServerOnly) if cfg.admin => Show::Admins,
        Some(Cause::ServerOnly) => Show::Nothing,
        Some(c) => Show::Users(c),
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
    /// Last cause found, and when.
    cause: Option<Cause>,
    checked: Option<Instant>,
    /// "Only the server", or any cause after a time when nothing was shown on purpose (see
    /// [`Quiet`]), was found at this time and is not shown yet: first one more attempt at
    /// the server has to fail, one that started after it was found. Right after the network comes
    /// back the targets answer before the client tries the server again; without this the admins
    /// would see "server not reachable" for up to a minute after every network outage.
    unconfirmed: Option<Instant>,
    /// The cause found before, shown while the new one is not confirmed.
    before: Option<Cause>,
    /// During "no network": the server was already asked again since Windows has a network.
    asked_again: bool,
    /// Nothing is shown although the server is away, and why.
    quiet: Option<Quiet>,
    /// The user hid the message; until the server answers again.
    dismissed: bool,
}

/// Why nothing is shown while the server is away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quiet {
    /// In a network where the server was never reached.
    Elsewhere,
    /// No network, most likely on purpose.
    Mobile,
}

/// What a look for the cause found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// Another cause than the one before (for the log).
    pub changed: bool,
    /// Try the server again now instead of waiting out the pause: the network came back, or only
    /// the server is left to blame.
    pub retry: bool,
}

impl Tracker {
    pub fn new(now: Instant) -> Self {
        Self {
            started: now,
            reached: false,
            failures: 0,
            first_failure: None,
            since: String::new(),
            cause: None,
            checked: None,
            unconfirmed: None,
            before: None,
            asked_again: false,
            quiet: None,
            dismissed: false,
        }
    }

    /// A failed attempt at the server that started at `attempt`.
    pub fn failed(&mut self, now: Instant, clock: &str, attempt: Instant) {
        if self.unconfirmed.is_some_and(|found| attempt >= found) {
            self.unconfirmed = None;
            self.before = None;
        }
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
        self.cause = None;
        self.checked = None;
        self.unconfirmed = None;
        self.before = None;
        self.asked_again = false;
        self.quiet = None;
        self.dismissed = false;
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

    /// Whether to look for the cause now (also without targets: "no network" is always checked).
    pub fn check_now(&self, cfg: &Offline, now: Instant) -> bool {
        self.due(cfg, now) && self.checked.is_none_or(|at| now.duration_since(at) >= CHECK_EVERY)
    }

    /// Keeps the cause found by a look that started at `now`.
    pub fn checked(&mut self, now: Instant, cause: Cause) -> Found {
        self.checked = Some(now);
        self.asked_again = false;
        let quiet = self.quiet.take();
        let previous = self.cause;
        let changed = previous != Some(cause);
        self.cause = Some(cause);
        if !changed {
            self.quiet = quiet;
            return Found { changed, retry: false };
        }
        if cause == Cause::ServerOnly {
            self.unconfirmed = Some(now);
            // What was not shown before does not show up now either.
            self.before = if quiet.is_none() { previous } else { None };
        } else {
            // Nothing was shown on purpose until now (away, flight mode): back in the office the
            // server may well answer, so one more attempt has to fail first. That also holds when
            // the cause changes while this attempt is still running. Without a network there is
            // nothing to wait for.
            self.unconfirmed = match quiet {
                _ if cause == Cause::NoNetwork => None,
                Some(_) => Some(now),
                None if self.before.is_none() => self.unconfirmed,
                None => None,
            };
            self.before = None;
        }
        // To "only the server", or away from a network cause (no network, names, local network,
        // internet): the server may well answer again.
        // Back from another network as well.
        let retry = cause == Cause::ServerOnly
            || quiet == Some(Quiet::Elsewhere)
            || previous.is_some_and(|p| p != Cause::ServerOnly);
        Found { changed, retry }
    }

    /// The computer is in a network where the server was never reached: no cause, no message, and
    /// the targets are not contacted. True when this is news (for the log).
    pub fn elsewhere(&mut self, now: Instant) -> bool {
        self.checked = Some(now);
        self.cause = None;
        self.unconfirmed = None;
        self.before = None;
        self.asked_again = false;
        self.quiet.replace(Quiet::Elsewhere) != Some(Quiet::Elsewhere)
    }

    /// After "no network" was found: whether that is most likely on purpose, see
    /// [`Place::mobile`]. True when nothing is shown from now on (for the log).
    pub fn mobile(&mut self, mobile: bool) -> bool {
        let quiet = (mobile && self.cause == Some(Cause::NoNetwork)).then_some(Quiet::Mobile);
        let news = quiet.is_some() && self.quiet != quiet;
        self.quiet = quiet;
        news
    }

    /// The user hid the message.
    pub fn dismiss(&mut self) {
        self.dismissed = true;
    }

    /// "No network" was found last: worth looking every second whether Windows has one again.
    pub fn without_network(&self) -> bool {
        self.failures > 0 && self.cause == Some(Cause::NoNetwork)
    }

    /// Whether Windows has a network again, looked up between two looks for the cause. True once
    /// per return of the network: ask the server now. The cause stays as it is until the next
    /// look, because right after the network comes up names and targets often do not answer yet
    /// and would give a wrong cause.
    pub fn network(&mut self, up: bool) -> bool {
        let ask = up && self.without_network() && !self.asked_again;
        self.asked_again = up;
        ask
    }

    #[cfg(test)]
    pub fn cause(&self) -> Option<Cause> {
        self.cause
    }

    pub fn show(&self, cfg: &Offline, now: Instant) -> Show {
        if (self.dismissed && cfg.dismiss) || (self.quiet.is_some() && cfg.quiet_away) {
            return Show::Nothing;
        }
        let cause = if self.unconfirmed.is_some() { self.before } else { self.cause };
        decide(cfg, self.due(cfg, now), cause)
    }
}

/// One log line for a cause: the cause and what each target did.
pub fn describe(cause: Cause, checks: &[Check], outcomes: &[Outcome]) -> String {
    let parts: Vec<String> =
        checks.iter().zip(outcomes).map(|(c, o)| format!("{} ({}): {}", c.name, c.scope, o.text())).collect();
    if parts.is_empty() {
        format!("cause: {}", cause.key())
    } else {
        format!("cause: {} ({})", cause.key(), parts.join(", "))
    }
}

/// Title and text with `{since}` filled in. A cause without its own text uses the general one.
pub fn texts(cfg: &Offline, show: Show, since: &str) -> (String, String) {
    let own = |t: &Text| {
        (
            if t.title.is_empty() { cfg.title.clone() } else { t.title.clone() },
            if t.message.is_empty() { cfg.message.clone() } else { t.message.clone() },
        )
    };
    let (title, message) = match show {
        Show::Admins => (cfg.admin_title.clone(), cfg.admin_message.clone()),
        Show::Users(Cause::NoNetwork) => own(&cfg.causes.no_network),
        Show::Users(Cause::Dns) => own(&cfg.causes.dns),
        Show::Users(Cause::LocalNetwork) => own(&cfg.causes.local_network),
        Show::Users(Cause::Internet) => own(&cfg.causes.internet),
        _ => (cfg.title.clone(), cfg.message.clone()),
    };
    (title.replace("{since}", since), message.replace("{since}", since))
}

// ---- checking targets --------------------------------------------------------------------

/// A web address (checked through the HTTP client of the program).
pub fn is_url(target: &str) -> bool {
    let t = target.to_ascii_lowercase();
    t.starts_with("http://") || t.starts_with("https://")
}

/// Host and port of a target: `host:port`, `[v6]:port` or a web address (port 80/443 by default).
pub fn host_of(target: &str) -> (String, u16) {
    let lower = target.trim().to_ascii_lowercase();
    let (rest, default) = if let Some(r) = lower.strip_prefix("https://") {
        (r, 443)
    } else if let Some(r) = lower.strip_prefix("http://") {
        (r, 80)
    } else {
        (lower.as_str(), 0)
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    if let Some(v6) = authority.strip_prefix('[') {
        let (host, after) = v6.split_once(']').unwrap_or((v6, ""));
        let port = after.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(default);
        return (host.to_string(), port);
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => (host.to_string(), port.parse().unwrap_or(default)),
        None => (authority.to_string(), default),
    }
}

/// Whether the host is an IP address rather than a name.
pub fn is_ip(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok()
}

/// Checks all targets at once. A target that has not finished in time counts as not reachable,
/// or as a failed name lookup when it was still looking up its name. `http` checks web addresses
/// (after the name was resolved here).
pub fn run_checks(checks: &[Check], http: Arc<dyn Fn(&str) -> bool + Send + Sync>) -> Vec<Outcome> {
    let (tx, rx) = mpsc::channel();
    let mut resolved = Vec::new();
    for (n, c) in checks.iter().enumerate() {
        let (tx, target, http) = (tx.clone(), c.target.clone(), http.clone());
        let (host, port) = host_of(&target);
        let done_lookup = Arc::new(AtomicBool::new(is_ip(&host)));
        resolved.push(done_lookup.clone());
        thread::spawn(move || {
            let addrs: Vec<SocketAddr> = match (host.as_str(), port).to_socket_addrs() {
                Ok(a) => a.collect(),
                Err(_) => Vec::new(),
            };
            if addrs.is_empty() {
                let _ = tx.send((n, Outcome::NameFailed));
                return;
            }
            done_lookup.store(true, Ordering::Relaxed);
            let ok = if is_url(&target) {
                http(&target)
            } else {
                addrs.iter().any(|addr| TcpStream::connect_timeout(addr, CHECK_TIMEOUT).is_ok())
            };
            let _ = tx.send((n, if ok { Outcome::Reachable } else { Outcome::Unreachable }));
        });
    }
    drop(tx);
    let mut results: Vec<Option<Outcome>> = vec![None; checks.len()];
    let deadline = Instant::now() + CHECK_TIMEOUT + Duration::from_millis(500);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok((n, o)) => results[n] = Some(o),
            Err(_) => break,
        }
    }
    results
        .into_iter()
        .zip(resolved)
        .map(|(r, looked_up)| {
            r.unwrap_or(if looked_up.load(Ordering::Relaxed) { Outcome::Unreachable } else { Outcome::NameFailed })
        })
        .collect()
}

/// For tests: a plain HTTP request without TLS; any answer counts.
#[cfg(test)]
pub fn plain_http_reachable(url: &str, timeout: Duration) -> bool {
    let (host, port) = host_of(url);
    let Ok(addrs) = (host.as_str(), port).to_socket_addrs() else { return false };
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
    use std::net::{Ipv4Addr, Ipv6Addr, TcpListener};
    use Outcome::{NameFailed as N, Reachable as R, Unreachable as U};

    fn on(value: u64, unit: &str) -> Offline {
        Offline { enabled: true, after_value: value, after_unit: unit.into(), ..Offline::default() }
    }

    fn check(name: &str, target: &str) -> Check {
        Check { name: name.into(), target: target.into(), scope: "local".into() }
    }

    fn ext(name: &str, target: &str) -> Check {
        Check { scope: "external".into(), ..check(name, target) }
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
    fn offline_json_without_causes() {
        // Targets without a scope count as local; the one message becomes the text for "unknown"
        // and stands in for causes without a text of their own.
        let saved: Saved = serde_json::from_str(
            r#"{"offline":{"enabled":true,"title":"Netz weg","message":"Seit {since}","checks":[{"name":"DC","target":"dc01:445"}]}}"#,
        )
        .unwrap();
        let cfg = saved.offline.normalized();
        assert_eq!(cfg.checks[0].scope, "local");
        assert_eq!(texts(&cfg, Show::Users(Cause::Unknown), "08:00"), ("Netz weg".into(), "Seit 08:00".into()));
        assert_eq!(texts(&cfg, Show::Users(Cause::Dns), "08:00"), ("Netz weg".into(), "Seit 08:00".into()));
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
        t.failed(t0, "09:41", t0);
        t.failed(t0, "09:42", t0);
        assert!(!t.due(&cfg, t0));
        t.failed(t0, "09:43", t0);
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
        t.failed(fail, "10:00", fail);
        assert!(!t.due(&cfg, fail + Duration::from_secs(119)));
        assert!(t.due(&cfg, fail + Duration::from_secs(120)));
        t.answered();
        assert!(!t.due(&cfg, fail + Duration::from_secs(500)), "an answer resets");
        // Never reached since the start (restart while the server is away): counted from the start.
        let mut t = Tracker::new(t0);
        t.failed(t0 + Duration::from_secs(50), "08:01", t0 + Duration::from_secs(50));
        assert!(!t.due(&cfg, t0 + Duration::from_secs(119)));
        assert!(t.due(&cfg, t0 + Duration::from_secs(120)));
        // No failed attempt yet (the first request still waits): not due.
        let t = Tracker::new(t0);
        assert!(!t.due(&cfg, t0 + Duration::from_secs(3600)));
    }

    #[test]
    fn targets_by_name_or_address() {
        assert_eq!(host_of("dc01.firma.local:445"), ("dc01.firma.local".into(), 445));
        assert_eq!(host_of("8.8.8.8:53"), ("8.8.8.8".into(), 53));
        assert_eq!(host_of("[2001:db8::1]:53"), ("2001:db8::1".into(), 53));
        assert_eq!(host_of("https://www.example.com/x"), ("www.example.com".into(), 443));
        assert_eq!(host_of("http://10.0.0.1:8080/"), ("10.0.0.1".into(), 8080));
        assert_eq!(host_of("https://[2001:db8::1]/"), ("2001:db8::1".into(), 443));
        assert!(is_ip("8.8.8.8") && is_ip("2001:db8::1") && !is_ip("dc01"));
    }

    #[test]
    fn adapter_addresses() {
        assert!(usable_address(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20))));
        assert!(usable_address("2a01:4f8::1".parse().unwrap()));
        assert!(!usable_address(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(!usable_address(IpAddr::V4(Ipv4Addr::new(169, 254, 3, 7))), "self-assigned (APIPA)");
        assert!(!usable_address(IpAddr::V6(Ipv6Addr::LOCALHOST)));
        assert!(!usable_address("fe80::1".parse().unwrap()), "link-local only");
        assert!(!usable_address(IpAddr::V4(Ipv4Addr::UNSPECIFIED)));
    }

    /// Every combination of the order in the order: no targets, names only, addresses only,
    /// mixed, local and external.
    #[test]
    fn cause_order() {
        let dc_name = check("DC", "dc01.firma.local:445");
        let dc_ip = check("DC-IP", "10.0.0.10:445");
        let web_name = ext("Web", "https://www.example.com");
        let dns_ip = ext("Google DNS", "8.8.8.8:53");
        // 1. No network wins over everything, with or without targets.
        assert_eq!(cause(false, &[], &[]), Cause::NoNetwork);
        assert_eq!(cause(false, std::slice::from_ref(&dc_ip), &[R]), Cause::NoNetwork);
        // No targets: nothing to tell apart.
        assert_eq!(cause(true, &[], &[]), Cause::Unknown);
        // 2. DNS: an address answers, a name fails to resolve.
        assert_eq!(cause(true, &[dc_ip.clone(), dc_name.clone()], &[R, N]), Cause::Dns);
        assert_eq!(cause(true, &[dns_ip.clone(), web_name.clone()], &[R, N]), Cause::Dns, "external pair");
        assert_eq!(cause(true, &[dns_ip.clone(), dc_name.clone()], &[R, N]), Cause::Dns, "mixed scopes");
        // …not when the name resolved and only timed out afterwards,
        assert_eq!(cause(true, &[dc_ip.clone(), dc_name.clone()], &[R, U]), Cause::LocalNetwork);
        // …not without any target given by address (names only: cannot tell DNS apart),
        assert_eq!(cause(true, &[dc_name.clone(), web_name.clone()], &[N, N]), Cause::LocalNetwork);
        assert_eq!(cause(true, &[dc_name.clone(), web_name.clone()], &[R, N]), Cause::Internet);
        // …and not when the address target does not answer either.
        assert_eq!(cause(true, &[dns_ip.clone(), web_name.clone()], &[U, N]), Cause::Internet);
        // 3. A local target out of reach (addresses only).
        assert_eq!(cause(true, &[dc_ip.clone(), dns_ip.clone()], &[U, R]), Cause::LocalNetwork);
        assert_eq!(cause(true, &[dc_ip.clone(), dns_ip.clone()], &[U, U]), Cause::LocalNetwork, "local first");
        // 4. Local fine, external out of reach.
        assert_eq!(cause(true, &[dc_ip.clone(), dns_ip.clone()], &[R, U]), Cause::Internet);
        assert_eq!(cause(true, &[dc_name.clone(), web_name.clone()], &[R, U]), Cause::Internet);
        // One external target of several answers: the internet works, that website is down.
        assert_eq!(
            cause(true, &[dc_ip.clone(), dns_ip.clone(), web_name.clone()], &[R, R, U]),
            Cause::ServerOnly,
            "one website down"
        );
        assert_eq!(cause(true, &[dns_ip.clone(), web_name.clone()], &[U, R]), Cause::ServerOnly, "port 53 blocked");
        assert_eq!(cause(true, &[dc_ip.clone(), dns_ip.clone(), web_name.clone()], &[R, U, U]), Cause::Internet);
        assert_eq!(cause(true, &[dc_ip.clone(), dns_ip.clone(), web_name.clone()], &[U, R, U]), Cause::LocalNetwork);
        // Only external targets / only local targets.
        assert_eq!(cause(true, std::slice::from_ref(&dns_ip), &[U]), Cause::Internet);
        assert_eq!(cause(true, std::slice::from_ref(&dc_name), &[U]), Cause::LocalNetwork);
        // 5. Everything answers: only the server.
        assert_eq!(
            cause(true, &[dc_ip.clone(), dc_name.clone(), web_name.clone(), dns_ip.clone()], &[R, R, R, R]),
            Cause::ServerOnly
        );
        assert_eq!(cause(true, std::slice::from_ref(&dc_name), &[R]), Cause::ServerOnly);
        // Missing outcomes count as not reachable.
        assert_eq!(cause(true, &[dc_ip, dns_ip], &[R]), Cause::Internet);
    }

    #[test]
    fn who_sees_what() {
        let user = on(1, "minutes");
        let admin = Offline { admin: true, ..user.clone() };
        for c in [Cause::NoNetwork, Cause::Dns, Cause::LocalNetwork, Cause::Internet, Cause::Unknown] {
            assert_eq!(decide(&user, true, Some(c)), Show::Users(c), "{c:?}: everyone");
            assert_eq!(decide(&admin, true, Some(c)), Show::Users(c), "{c:?}: admins too");
        }
        assert_eq!(
            decide(&user, true, Some(Cause::ServerOnly)),
            Show::Nothing,
            "only the server: users see nothing new"
        );
        assert_eq!(decide(&admin, true, Some(Cause::ServerOnly)), Show::Admins);
        assert_eq!(decide(&admin, false, Some(Cause::Dns)), Show::Nothing, "before the threshold");
        assert_eq!(decide(&admin, true, None), Show::Nothing, "before the first look");
        assert_eq!(decide(&Offline { enabled: false, ..user }, true, Some(Cause::Dns)), Show::Nothing);
    }

    #[test]
    fn causes_in_the_tracker() {
        let t0 = Instant::now();
        let cfg = Offline { admin: true, ..on(2, "attempts") };
        let mut t = Tracker::new(t0);
        t.failed(t0, "07:00", t0);
        assert!(!t.check_now(&cfg, t0), "not before the threshold");
        t.failed(t0, "07:00", t0);
        assert!(t.check_now(&cfg, t0), "also without targets: no network is always checked");
        assert!(t.checked(t0, Cause::ServerOnly).changed, "first cause is a change");
        assert_eq!(t.show(&cfg, t0), Show::Nothing, "only the server: not before one more attempt failed");
        t.failed(t0, "07:00", t0);
        assert_eq!(t.show(&cfg, t0), Show::Admins);
        assert!(!t.check_now(&cfg, t0 + Duration::from_secs(29)), "at most every 30 seconds");
        assert!(t.check_now(&cfg, t0 + CHECK_EVERY));
        assert!(!t.checked(t0 + CHECK_EVERY, Cause::ServerOnly).changed, "same cause: no new log line");
        assert!(t.checked(t0 + CHECK_EVERY, Cause::Internet).changed);
        assert_eq!(t.show(&cfg, t0 + CHECK_EVERY), Show::Users(Cause::Internet));
        let checks = [check("DC", "10.0.0.10:445"), ext("Web", "https://x")];
        assert_eq!(
            describe(Cause::Internet, &checks, &[R, N]),
            "cause: internet (DC (local): reachable, Web (external): name not resolved)"
        );
        assert_eq!(describe(Cause::NoNetwork, &[], &[]), "cause: no_network");
        t.answered();
        assert_eq!((t.show(&cfg, t0), t.cause()), (Show::Nothing, None), "the server is back: gone");
    }

    /// Feedback 20.12.: network back after an outage. The targets answer before the client tries
    /// the server again; that must not give the admins "server not reachable".
    #[test]
    fn network_back_no_false_admin_message() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let cfg = Offline { admin: true, ..on(1, "attempts") };
        let mut t = Tracker::new(t0);
        t.answered();
        t.failed(at(0), "18:12", at(0));
        assert_eq!(t.checked(at(1), Cause::NoNetwork), Found { changed: true, retry: false });
        assert_eq!(t.show(&cfg, at(1)), Show::Users(Cause::NoNetwork));
        // The cable is back: the targets answer, the server is still to be asked.
        assert_eq!(t.checked(at(30), Cause::ServerOnly), Found { changed: true, retry: true }, "ask the server now");
        assert_eq!(t.show(&cfg, at(30)), Show::Users(Cause::NoNetwork), "still the message from before");
        // An attempt that started before the targets answered again proves nothing.
        t.failed(at(31), "18:12", at(25));
        assert_eq!(t.show(&cfg, at(31)), Show::Users(Cause::NoNetwork));
        // The attempt right after it: the server answers. No admin message at any point.
        t.answered();
        assert_eq!(t.show(&cfg, at(31)), Show::Nothing);
    }

    fn net(gateway: &str, mac: &str) -> Net {
        Net::new(Some(gateway.parse().unwrap()), "{A1}", "Firma.local", mac.into())
    }

    /// Office, home with and without VPN, hotel with the office's addresses.
    #[test]
    fn known_networks() {
        let vpn = || Net::new(None, "{VPN}", "firma.local", String::new());
        let home = Net::new(Some("192.168.178.1".parse().unwrap()), "{WLAN}", "fritz.box", "aa".into());
        let mut place = Place::default();
        assert!(place.known(std::slice::from_ref(&home)), "nothing learned yet: as before");
        place.learn(Some(net("192.168.1.1", "")), Some(true));
        // The gateway's hardware address is added once Windows knows it, and kept.
        place.learn(Some(net("192.168.1.1", "01")), Some(true));
        place.learn(Some(net("192.168.1.1", "")), None);
        assert_eq!((place.networks.len(), place.networks[0].gateway_mac.as_str(), place.wired), (1, "01", Some(true)));
        assert!(place.known(&[net("192.168.1.1", "01")]) && place.known(&[net("192.168.1.1", "")]));
        assert!(!place.known(&[net("192.168.1.1", "99")]), "same addresses, another gateway: a hotel");
        // At home the server answers through the VPN: that is learned, the home network is not.
        place.learn(Some(vpn()), Some(false));
        assert!(place.known(&[home.clone(), vpn()]), "VPN connected: an outage is an outage");
        assert!(!place.known(std::slice::from_ref(&home)), "VPN off: somewhere else");
        assert!(!place.known(&[]));
        // The oldest ones are dropped; the most recent one is first.
        for i in 0..30 {
            place.learn(Some(net(&format!("10.0.{i}.1"), "")), None);
        }
        assert_eq!((place.networks.len(), place.networks[0].key.as_str()), (20, "gateway 10.0.29.1 firma.local"));
        assert!(!place.known(&[vpn()]));
    }

    #[test]
    fn no_network_on_purpose() {
        let place = |wired| Place { wired, ..Place::default() };
        assert!(!place(Some(true)).mobile(false), "cable pulled or switch down: an outage");
        assert!(!place(None).mobile(false), "not known yet: as before");
        assert!(place(Some(false)).mobile(false), "was on Wi-Fi: flight mode or left");
        assert!(place(Some(true)).mobile(true), "on battery: undocked");
    }

    /// Nothing is shown in another network, also not what was found before; back in the office
    /// the server is asked at once.
    #[test]
    fn quiet_elsewhere() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let cfg = Offline { admin: true, ..on(1, "attempts") };
        let mut t = Tracker::new(t0);
        t.failed(at(0), "08:00", at(0));
        t.checked(at(1), Cause::LocalNetwork);
        assert_eq!(t.show(&cfg, at(1)), Show::Users(Cause::LocalNetwork));
        assert!(t.elsewhere(at(31)));
        assert!(!t.elsewhere(at(61)), "one log line");
        assert_eq!(t.show(&cfg, at(61)), Show::Nothing);
        assert!(!t.check_now(&cfg, at(62)) && t.check_now(&cfg, at(91)), "looked at as often as before");
        assert_eq!(t.checked(at(91), Cause::LocalNetwork), Found { changed: true, retry: true });
        assert_eq!(t.show(&cfg, at(91)), Show::Nothing, "asks the server first");
        t.failed(at(92), "08:01", at(91));
        assert_eq!(t.show(&cfg, at(92)), Show::Users(Cause::LocalNetwork));
        // Switched off by the admin: as in 0.13.0.
        t.elsewhere(at(121));
        t.checked(at(151), Cause::Internet);
        t.mobile(false);
        t.failed(at(152), "08:02", at(151));
        assert_eq!(t.show(&Offline { quiet_away: false, ..cfg.clone() }, at(152)), Show::Users(Cause::Internet));
    }

    /// Back in the office after home or flight mode: no message before the server was asked again,
    /// whatever the cause looks like in that moment.
    #[test]
    fn quiet_until_asked_again_when_back() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let cfg = on(1, "minutes");
        for flight_mode in [false, true] {
            for cause in [Cause::Unknown, Cause::LocalNetwork, Cause::Dns, Cause::Internet] {
                let away = || {
                    let mut t = Tracker::new(t0);
                    t.answered();
                    t.failed(at(0), "08:00", at(0));
                    if flight_mode {
                        t.checked(at(60), Cause::NoNetwork);
                        t.mobile(true);
                    } else {
                        t.elsewhere(at(60));
                    }
                    // An attempt from before the return says nothing about the office.
                    let found = t.checked(at(90), cause);
                    t.mobile(false);
                    assert!(found.retry);
                    t.failed(at(91), "08:01", at(80));
                    assert_eq!(t.show(&cfg, at(91)), Show::Nothing, "{cause:?}");
                    t
                };
                // The server answers: never a message.
                let mut t = away();
                t.answered();
                assert_eq!(t.show(&cfg, at(92)), Show::Nothing);
                // A real outage: shown as soon as the attempt failed.
                let mut t = away();
                t.failed(at(95), "08:01", at(91));
                assert_eq!(t.show(&cfg, at(95)), Show::Users(cause));
                // Another cause while the attempt is still running: still waits for it.
                let mut t = away();
                let other = if cause == Cause::Dns { Cause::Internet } else { Cause::Dns };
                t.checked(at(120), other);
                assert_eq!(t.show(&cfg, at(120)), Show::Nothing, "{cause:?} -> {other:?}");
                t.failed(at(136), "08:02", at(91));
                assert_eq!(t.show(&cfg, at(136)), Show::Users(other));
            }
        }
    }

    /// Flight mode: "no network" stays hidden, also in the moment the network comes back.
    #[test]
    fn quiet_in_flight_mode() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let cfg = Offline { admin: true, ..on(1, "attempts") };
        let mut t = Tracker::new(t0);
        t.failed(at(0), "08:00", at(0));
        t.checked(at(1), Cause::NoNetwork);
        assert!(t.mobile(true));
        assert_eq!(t.show(&cfg, at(1)), Show::Nothing);
        assert_eq!(t.show(&Offline { quiet_away: false, ..cfg.clone() }, at(1)), Show::Users(Cause::NoNetwork));
        t.checked(at(31), Cause::NoNetwork);
        assert!(!t.mobile(true), "one log line");
        assert_eq!(t.show(&cfg, at(31)), Show::Nothing);
        assert!(t.network(true), "still asks the server as soon as there is a network");
        t.checked(at(61), Cause::ServerOnly);
        t.mobile(false);
        assert_eq!(t.show(&cfg, at(61)), Show::Nothing, "not the hidden cause from before");
        // The charger is plugged in while there still is no network: now it is shown.
        t.checked(at(91), Cause::NoNetwork);
        assert!(!t.mobile(false));
        assert_eq!(t.show(&cfg, at(91)), Show::Users(Cause::NoNetwork));
    }

    /// Hidden by the user: for this outage, whatever the cause becomes; the next one is shown.
    #[test]
    fn dismissed_until_the_server_answers() {
        let t0 = Instant::now();
        let cfg = on(1, "attempts");
        let mut t = Tracker::new(t0);
        t.failed(t0, "08:00", t0);
        t.checked(t0, Cause::Internet);
        t.dismiss();
        assert_eq!(t.show(&cfg, t0), Show::Nothing);
        t.checked(t0, Cause::LocalNetwork);
        assert_eq!(t.show(&cfg, t0), Show::Nothing);
        assert_eq!(t.show(&Offline { dismiss: false, ..cfg.clone() }, t0), Show::Users(Cause::LocalNetwork));
        t.answered();
        t.failed(t0, "09:00", t0);
        t.checked(t0, Cause::Internet);
        assert_eq!(t.show(&cfg, t0), Show::Users(Cause::Internet));
    }

    #[test]
    fn causes_switched_off() {
        let cfg = Offline { admin: true, off: vec!["no_network".into(), "server_only".into()], ..on(1, "attempts") };
        assert_eq!(decide(&cfg, true, Some(Cause::NoNetwork)), Show::Nothing);
        assert_eq!(decide(&cfg, true, Some(Cause::ServerOnly)), Show::Nothing);
        assert_eq!(decide(&cfg, true, Some(Cause::Internet)), Show::Users(Cause::Internet));
        // Settings from 0.13.0, on disk or from the server: hiding allowed, quiet when away.
        let old: Offline = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(old.dismiss && old.quiet_away && old.off.is_empty());
        let saved: Saved = serde_json::from_str(r#"{"offline":{"enabled":true}}"#).unwrap();
        assert_eq!(saved.place, Place::default());
    }

    /// Between two looks for the cause: one attempt per return of the network, the message stays
    /// until the server answers, and no other cause is claimed.
    #[test]
    fn network_back_between_two_looks() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let cfg = Offline { admin: true, ..on(1, "attempts") };
        let mut t = Tracker::new(t0);
        t.answered();
        assert!(!t.without_network() && !t.network(true), "no outage");
        t.failed(at(0), "08:55", at(0));
        t.checked(at(1), Cause::NoNetwork);
        assert!(t.without_network());
        assert!(!t.network(false));
        assert!(t.network(true), "ask the server now");
        assert!(!t.network(true), "only once");
        t.failed(at(5), "08:55", at(5));
        assert_eq!(t.show(&cfg, at(5)), Show::Users(Cause::NoNetwork), "not ready yet: the message stays");
        assert!(!t.network(false), "gone again");
        assert!(t.network(true), "and back again");
        t.answered();
        assert_eq!(t.show(&cfg, at(8)), Show::Nothing);
        assert!(!t.without_network());
        // Other causes: nothing to look for.
        t.failed(at(20), "08:56", at(20));
        t.checked(at(21), Cause::Internet);
        assert!(!t.without_network() && !t.network(true));
    }

    #[test]
    fn server_only_shown_after_one_more_failed_attempt() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let cfg = Offline { admin: true, ..on(1, "attempts") };
        let mut t = Tracker::new(t0);
        t.answered();
        t.failed(at(0), "09:00", at(0));
        // Only the server from the first look on: nothing until the next attempt fails.
        assert_eq!(t.checked(at(1), Cause::ServerOnly), Found { changed: true, retry: true });
        assert_eq!(t.show(&cfg, at(1)), Show::Nothing);
        t.failed(at(2), "09:00", at(2));
        assert_eq!(t.show(&cfg, at(2)), Show::Admins);
        // Stays shown; the same cause again asks for no extra attempt.
        assert_eq!(t.checked(at(32), Cause::ServerOnly), Found { changed: false, retry: false });
        assert_eq!(t.show(&cfg, at(32)), Show::Admins);
        // Users without the admin message see nothing either way.
        assert_eq!(t.show(&Offline { admin: false, ..cfg.clone() }, at(32)), Show::Nothing);
    }

    #[test]
    fn retry_when_the_network_cause_goes_away() {
        let t0 = Instant::now();
        let mut t = Tracker::new(t0);
        t.failed(t0, "09:00", t0);
        assert!(!t.checked(t0, Cause::Dns).retry, "first look: nothing came back");
        assert!(t.checked(t0, Cause::Internet).retry, "names work again");
        assert!(!t.checked(t0, Cause::Internet).retry, "unchanged");
        assert!(t.checked(t0, Cause::LocalNetwork).retry);
        assert!(t.checked(t0, Cause::ServerOnly).retry);
        assert!(!t.checked(t0, Cause::NoNetwork).retry, "from only the server to no network: no point");
    }

    #[test]
    fn texts_per_cause() {
        let cfg = Offline {
            title: "Verbindung".into(),
            message: "Seit {since} keine Verbindung.".into(),
            causes: Causes {
                no_network: Text { title: "Kein Netz".into(), message: "Kabel prüfen.".into() },
                dns: Text { title: "DNS".into(), message: String::new() },
                ..Causes::default()
            },
            admin_title: "Server {since}".into(),
            admin_message: "Bitte prüfen".into(),
            ..on(1, "minutes")
        };
        assert_eq!(texts(&cfg, Show::Users(Cause::NoNetwork), "09:41"), ("Kein Netz".into(), "Kabel prüfen.".into()));
        assert_eq!(
            texts(&cfg, Show::Users(Cause::Dns), "09:41"),
            ("DNS".into(), "Seit 09:41 keine Verbindung.".into())
        );
        assert_eq!(texts(&cfg, Show::Users(Cause::Internet), "09:41").0, "Verbindung", "no own text: the general one");
        assert_eq!(texts(&cfg, Show::Admins, "09:41").0, "Server 09:41");
        // {since} in the title of a cause's own text (feedback 20.12.), title and text alike.
        let own = Offline {
            causes: Causes {
                internet: Text { title: "Internet weg seit {since}".into(), message: "Seit {since}.".into() },
                ..Causes::default()
            },
            ..cfg
        };
        assert_eq!(
            texts(&own, Show::Users(Cause::Internet), "14:46"),
            ("Internet weg seit 14:46".into(), "Seit 14:46.".into())
        );
    }

    #[test]
    fn file_read_write_damaged() {
        let dir = std::env::temp_dir().join(format!("notiflag-offline-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("offline.json");
        assert_eq!(load(&path), Ok(None), "no file yet");
        let saved = Saved {
            offline: Offline {
                checks: vec![check("DC", "dc01:445"), ext("DNS", "8.8.8.8:53")],
                causes: Causes { internet: Text { title: "I".into(), message: "M".into() }, ..Causes::default() },
                admin: true,
                admin_title: "A".into(),
                ..on(4, "minutes")
            },
            display: Some(serde_json::json!({"position": "bottom"})),
            place: Place { networks: vec![net("192.168.1.1", "01")], wired: Some(true) },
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
            check("by name", &format!("localhost:{}", open.local_addr().unwrap().port())),
        ];
        let http: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|u: &str| plain_http_reachable(u, CHECK_TIMEOUT));
        let started = Instant::now();
        assert_eq!(run_checks(&checks, http), vec![R, U, R, N, R]);
        assert!(started.elapsed() < CHECK_TIMEOUT + Duration::from_secs(1));
    }
}
