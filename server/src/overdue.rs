//! Computers that stopped contacting the server: the overview for admins.
//!
//! A client asks the server about every 25 seconds (long poll). A computer counts as overdue when
//! it was there in the last 24 hours, has been quiet for longer than the time set
//! (`overdue_minutes`, 5 by default) and did not sign off: clients from 0.13 on say goodbye when
//! the user signs out, Windows shuts down or the computer goes to sleep, so the end of the working
//! day does not show up here. A terminal server is signed off with its last session. Computers
//! switched off for longer are not an outage and do not count.

use crate::store::Computer;
use std::sync::atomic::{AtomicI64, Ordering};

/// Only computers seen within this time count.
pub const ACTIVE_WINDOW: i64 = 24 * 3600;

/// When this server started: right after a restart (an update, say) every client looks quiet
/// until it is back, which takes up to a minute. Quiet time counts from the start at the earliest.
static STARTED: AtomicI64 = AtomicI64::new(0);

pub fn started(at: i64) {
    STARTED.store(at, Ordering::Relaxed);
}

pub fn server_started() -> i64 {
    STARTED.load(Ordering::Relaxed)
}

/// Signed off after its last contact: switched off, signed out or asleep on purpose.
pub fn signed_off(c: &Computer) -> bool {
    c.signed_off_at >= c.last_seen
}

/// Expected to be there: seen in the last 24 hours and not signed off since.
pub fn active(c: &Computer, now: i64) -> bool {
    now - c.last_seen <= ACTIVE_WINDOW && !signed_off(c)
}

/// Quiet for longer than `minutes` – counted from the start of the server at the earliest.
pub fn overdue(c: &Computer, now: i64, minutes: i64, started: i64) -> bool {
    active(c, now) && now - c.last_seen.max(started) > minutes * 60
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(last_seen: i64, signed_off_at: i64) -> Computer {
        Computer {
            computer: "pc".into(),
            user: "anna".into(),
            version: "0.13.0".into(),
            last_seen,
            entra: false,
            entra_oid: String::new(),
            signed_off_at,
            off_reason: String::new(),
            first_seen: 0,
            terminal: false,
        }
    }

    #[test]
    fn which_computers_are_overdue() {
        let now = 1_800_000_000;
        // A regular client asks every 25 seconds: never overdue.
        assert!(!overdue(&pc(now - 25, 0), now, 5, 0));
        // Quiet for 5 minutes and a bit: overdue; exactly 5 minutes: not yet.
        assert!(overdue(&pc(now - 301, 0), now, 5, 0));
        assert!(!overdue(&pc(now - 300, 0), now, 5, 0));
        assert!(!overdue(&pc(now - 301, 0), now, 10, 0), "the time is adjustable");
        // Gone for longer than a day (weekend, holidays, switched off for weeks): not an outage.
        assert!(overdue(&pc(now - ACTIVE_WINDOW, 0), now, 5, 0));
        assert!(!overdue(&pc(now - ACTIVE_WINDOW - 1, 0), now, 5, 0));
        assert!(!overdue(&pc(now - 21 * 86400, 0), now, 5, 0));
        // Signed off (shut down, signed out, asleep) after its last contact: not overdue.
        assert!(!overdue(&pc(now - 3600, now - 3590), now, 5, 0));
        assert!(!active(&pc(now - 3600, now - 3600), now));
        // Signed off earlier, then back and quiet again: overdue.
        assert!(overdue(&pc(now - 3600, now - 7200), now, 5, 0));
        // Active: there within the day and not signed off.
        assert!(active(&pc(now - 25, 0), now) && active(&pc(now - 3600, 0), now));
    }

    #[test]
    fn a_restart_of_the_server_is_not_an_outage() {
        let now = 1_800_000_000;
        // The server was away for 20 minutes; clients come back within a minute.
        assert!(!overdue(&pc(now - 1200, 0), now, 5, now - 60), "quiet time counts from the start");
        assert!(overdue(&pc(now - 1200, 0), now, 5, now - 400), "still quiet 5 minutes after the start");
    }
}
