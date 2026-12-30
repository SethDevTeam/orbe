//! Orb hide/return schedule (BubbleStatus-inspired drag physics contract).
//!
//! The orb is a floating character over the app (Clippy-style). Dragging it
//! strongly hides it; hiding is penalised on repetition:
//! - 1st hide: returns slowly in 6 s (< 10 s).
//! - 2nd hide: stays hidden 6 s + 30 s extra = 36 s.
//! - 3rd+ hide: never returns on its own; only an explicit call or a
//!   focus/app reopen after at least 60 s brings it back.
//!   Calling it explicitly resets the streak.

use chrono::{DateTime, Duration, Utc};

/// Auto-return delay after the first hide (< 10 s).
pub const HIDE_RETURN_SECS: i64 = 6;
/// Extra penalty for a repeat hide.
pub const HIDE_EXTRA_SECS: i64 = 30;
/// Focus/app-reopen grace for the locked (3rd+) hide.
pub const HIDE_LOCK_SECS: i64 = 60;

/// Hide streak + timestamp of the latest hide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrbHide {
    pub count: u32,
    pub hidden_at: Option<DateTime<Utc>>,
}

impl OrbHide {
    /// Record a hide at `now`; returns the new streak count.
    pub fn hide(&mut self, now: DateTime<Utc>) -> u32 {
        self.count = self.count.saturating_add(1);
        self.hidden_at = Some(now);
        self.count
    }

    /// When the orb returns on its own, if at all. `None` = locked until an
    /// explicit call or a focus/app reopen after `HIDE_LOCK_SECS`.
    pub fn auto_return_at(&self) -> Option<DateTime<Utc>> {
        let at = self.hidden_at?;
        match self.count {
            0 => None,
            1 => Some(at + Duration::seconds(HIDE_RETURN_SECS)),
            2 => Some(at + Duration::seconds(HIDE_RETURN_SECS + HIDE_EXTRA_SECS)),
            _ => None,
        }
    }

    /// Whether focus/app-reopen may bring a locked orb back (`count >= 3`
    /// needs `HIDE_LOCK_SECS` elapsed; earlier counts can always re-show).
    pub fn focus_can_restore(&self, now: DateTime<Utc>) -> bool {
        match (self.count, self.hidden_at) {
            (0, _) => true,
            (1..=2, Some(_)) => true,
            (_, Some(at)) => now >= at + Duration::seconds(HIDE_LOCK_SECS),
            (_, None) => false,
        }
    }

    /// Explicit call is always allowed and resets the streak.
    pub fn explicit_call(&mut self) {
        self.count = 0;
        self.hidden_at = None;
    }

    /// Auto-return tick: true when the orb should re-emerge at `now`. The
    /// streak is kept (only an explicit call or a focus restore resets it), so
    /// hiding it again after returning escalates to the 30 s penalty / lock.
    pub fn tick(&mut self, now: DateTime<Utc>) -> bool {
        match self.auto_return_at() {
            Some(at) if now >= at => {
                self.hidden_at = None;
                true
            }
            _ => false,
        }
    }

    /// Focus/app reopen: restores a locked orb once the grace elapsed and
    /// resets the streak. Earlier hide counts are governed by their timers.
    pub fn on_focus(&mut self, now: DateTime<Utc>) -> bool {
        if self.count < 3 {
            return false;
        }
        if self.focus_can_restore(now) {
            self.count = 0;
            self.hidden_at = None;
            true
        } else {
            false
        }
    }
}

/// Flick speed (px/s) above which a drag hides the orb (BubbleStatus-like).
pub const FLICK_HIDE_PX_S: f64 = 1600.0;
/// Drag distance (px) that counts as a click at most.
pub const CLICK_MAX_DIST: f64 = 6.0;
/// Pointer travel (px) before a press becomes a drag.
pub const DRAG_THRESHOLD: f64 = 4.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap()
    }

    #[test]
    fn first_hide_returns_within_ten_seconds() {
        let mut h = OrbHide::default();
        let t = t0();
        assert_eq!(h.hide(t), 1);
        let ret = h.auto_return_at().unwrap();
        assert_eq!((ret - t).num_seconds(), HIDE_RETURN_SECS);
        assert!((ret - t).num_seconds() < 10);
        assert!(!h.tick(t + Duration::seconds(5)));
        assert!(h.tick(ret));
        assert_eq!(
            h.count, 1,
            "streak survives auto-return; next hide escalates"
        );
    }

    #[test]
    fn second_hide_adds_thirty_seconds() {
        let mut h = OrbHide::default();
        let t = t0();
        h.hide(t);
        assert!(h.tick(t + Duration::seconds(HIDE_RETURN_SECS)));
        let t2 = t + Duration::seconds(10);
        h.hide(t2);
        assert_eq!(h.count, 2);
        assert_eq!(h.auto_return_at().unwrap() - t2, Duration::seconds(36));
        assert!(!h.tick(t2 + Duration::seconds(35)));
        assert!(h.tick(t2 + Duration::seconds(36)));
        assert_eq!(h.count, 2);
    }

    #[test]
    fn third_hide_is_locked_until_call_or_focus_after_a_minute() {
        let mut h = OrbHide::default();
        let t = t0();
        h.hide(t);
        h.hide(t);
        h.hide(t);
        assert!(h.auto_return_at().is_none());
        assert!(
            !h.tick(t + Duration::days(1)),
            "no auto-return after 3rd hide"
        );
        assert!(!h.focus_can_restore(t + Duration::seconds(59)));
        assert!(!h.on_focus(t + Duration::seconds(59)));
        assert!(h.focus_can_restore(t + Duration::seconds(60)));
        assert!(h.on_focus(t + Duration::seconds(60)));
        assert_eq!(h.count, 0);

        let mut g = OrbHide::default();
        g.hide(t);
        g.hide(t);
        g.hide(t);
        g.explicit_call();
        assert_eq!(g.count, 0);
        assert!(g.focus_can_restore(t), "explicit call always restores");
    }

    #[test]
    fn focus_does_not_override_early_hide_timers() {
        let mut h = OrbHide::default();
        let t = t0();
        h.hide(t);
        assert!(!h.on_focus(t + Duration::seconds(1)));
        assert_eq!(h.count, 1);
    }
}
