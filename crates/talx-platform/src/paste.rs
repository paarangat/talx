//! The part of pasting that is the same everywhere: when is it safe to put the old clipboard back.
//!
//! A paste shortcut only *asks* the other app to paste. The app reads the clipboard when it gets
//! round to it, so restoring after a fixed delay pastes the old clipboard into slow apps. Instead
//! the text is offered as a promise and the system says when somebody collects it.
//!
//! [`Handover`] turns those reports into one decision. It has no clock and touches no clipboard,
//! so the rules can be tested without either:
//!
//! ```
//! # use std::time::Instant;
//! # use talx_platform::paste::{Handover, Next, Receipts};
//! let mut handover = Handover::new(Receipts::Reported);
//! handover.shortcut_sent(Instant::now());
//! // … the system calls back when an app collects the text:
//! handover.collected(Instant::now());
//! match handover.next(Instant::now()) {
//!     Next::Wait(_for) => { /* sleep or pump messages for at most this long, then ask again */ }
//!     Next::Restore => { /* put the old clipboard back, if the clipboard is still ours */ }
//!     Next::KeepText => { /* `copy(text)`, answer `Inserted::Copied(Some(PasteBlocked))` */ }
//!     Next::HandsOff => { /* the user copied something newer; answer `Inserted::Pasted` */ }
//! }
//! ```
//!
//! The idea of read receipts comes from Handy (https://github.com/cjpais/Handy), MIT,
//! Copyright (c) 2025 CJ Pais.

use std::time::{Duration, Instant};

/// Apps such as Chromium look at the clipboard several times for one paste.
pub const QUIET: Duration = Duration::from_millis(200);

/// Long enough for a loaded remote desktop, short enough that a lost shortcut does not hold up
/// the user for ever.
pub const GIVE_UP: Duration = Duration::from_secs(8);

/// Without receipts, how long an app gets to collect the text.
pub const BLIND: Duration = Duration::from_millis(800);

/// How long to hold Ctrl or Cmd after the V. Faster shortcuts are dropped on some computers.
pub const HOLD_MODIFIER: Duration = Duration::from_millis(100);

/// How long to wait for the user to let go of Ctrl, Alt, Shift and Cmd before pressing our own.
pub const RELEASE_MODIFIERS: Duration = Duration::from_secs(1);

/// Whether this system says when an app collects the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receipts {
    /// macOS and Windows.
    Reported,
    /// Linux.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Ask again after this long, or sooner when something is reported.
    Wait(Duration),
    /// The app has the text. Put the old clipboard back.
    Restore,
    /// No app collected the text. Leave it on the clipboard as an ordinary copy and say so.
    KeepText,
    /// The user copied something else meanwhile. Touch nothing.
    HandsOff,
}

/// One paste, from offering the text until the clipboard is settled.
#[derive(Clone, Debug)]
pub struct Handover {
    receipts: Receipts,
    sent_at: Option<Instant>,
    failed: bool,
    last_collected: Option<Instant>,
    replaced: bool,
}

impl Handover {
    /// Call right before the text is offered, so that no report comes too early.
    pub fn new(receipts: Receipts) -> Self {
        Self {
            receipts,
            sent_at: None,
            failed: false,
            last_collected: None,
            replaced: false,
        }
    }

    /// Call immediately *before* sending the shortcut: a quick app may collect the text while the
    /// keys are still being sent.
    pub fn shortcut_sent(&mut self, now: Instant) {
        self.sent_at = Some(now);
    }

    /// The system refused the shortcut, or there is nothing to paste into, so no app is going to
    /// collect the text. If one did after all, that counts.
    pub fn shortcut_failed(&mut self) {
        self.failed = true;
    }

    /// Some app collected the text. Before the shortcut that is a clipboard manager reacting to
    /// the change, which says nothing about the paste.
    pub fn collected(&mut self, now: Instant) {
        if self.sent_at.is_some() {
            self.last_collected = Some(now);
        }
    }

    /// Something else is on the clipboard now.
    pub fn replaced(&mut self) {
        self.replaced = true;
    }

    /// Whether the app has taken the text.
    pub fn was_collected(&self) -> bool {
        self.last_collected.is_some()
    }

    pub fn next(&self, now: Instant) -> Next {
        if self.replaced {
            return Next::HandsOff;
        }
        if self.failed && self.last_collected.is_none() {
            return Next::KeepText;
        }
        let Some(sent_at) = self.sent_at else {
            // The caller is still waiting for the user to let go of the keys.
            return Next::Wait(QUIET);
        };
        let (since, patience, then) = match (self.last_collected, self.receipts) {
            (Some(at), _) => (at, QUIET, Next::Restore),
            (None, Receipts::Unavailable) => (sent_at, BLIND, Next::Restore),
            (None, Receipts::Reported) => (sent_at, GIVE_UP, Next::KeepText),
        };
        match patience.checked_sub(now.saturating_duration_since(since)) {
            Some(left) if !left.is_zero() => Next::Wait(left),
            _ => then,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn sent(receipts: Receipts) -> (Handover, Instant) {
        let now = Instant::now();
        let mut h = Handover::new(receipts);
        h.shortcut_sent(now);
        (h, now)
    }

    #[test]
    fn restores_only_after_a_quiet_moment() {
        let (mut h, t) = sent(Receipts::Reported);
        h.collected(t + 30 * MS);
        assert_eq!(h.next(t + 31 * MS), Next::Wait(199 * MS));
        // A second look at the clipboard starts the wait again.
        h.collected(t + 200 * MS);
        assert_eq!(h.next(t + 231 * MS), Next::Wait(169 * MS));
        assert_eq!(h.next(t + 400 * MS), Next::Restore);
    }

    #[test]
    fn a_clipboard_manager_reading_early_is_not_the_app() {
        let t = Instant::now();
        let mut h = Handover::new(Receipts::Reported);
        h.collected(t);
        h.shortcut_sent(t + 50 * MS);
        assert!(!h.was_collected());
        assert_eq!(h.next(t + 1050 * MS), Next::Wait(GIVE_UP - 1000 * MS));
    }

    #[test]
    fn text_nobody_collected_stays_on_the_clipboard() {
        let (h, t) = sent(Receipts::Reported);
        assert_eq!(h.next(t + GIVE_UP - MS), Next::Wait(MS));
        assert_eq!(h.next(t + GIVE_UP), Next::KeepText);
    }

    #[test]
    fn a_very_slow_app_still_gets_the_text_and_the_quiet_period() {
        let (mut h, t) = sent(Receipts::Reported);
        h.collected(t + GIVE_UP - MS);
        assert_eq!(h.next(t + GIVE_UP), Next::Wait(QUIET - MS));
        assert_eq!(h.next(t + GIVE_UP + QUIET), Next::Restore);
    }

    #[test]
    fn a_refused_shortcut_keeps_the_text_at_once() {
        let (mut h, t) = sent(Receipts::Reported);
        h.shortcut_failed();
        assert_eq!(h.next(t), Next::KeepText);
    }

    #[test]
    fn a_text_that_arrived_anyway_counts() {
        let (mut h, t) = sent(Receipts::Reported);
        h.shortcut_failed();
        h.collected(t);
        assert_eq!(h.next(t + QUIET), Next::Restore);
    }

    #[test]
    fn what_the_user_copied_wins_over_everything() {
        let (mut h, t) = sent(Receipts::Reported);
        h.collected(t);
        h.shortcut_failed();
        h.replaced();
        assert_eq!(h.next(t + 60 * QUIET), Next::HandsOff);
    }

    #[test]
    fn without_receipts_the_app_gets_a_fixed_time() {
        let (h, t) = sent(Receipts::Unavailable);
        assert_eq!(h.next(t + BLIND - MS), Next::Wait(MS));
        assert_eq!(h.next(t + BLIND), Next::Restore);
    }

    #[test]
    fn waits_while_the_user_still_holds_keys() {
        let h = Handover::new(Receipts::Reported);
        assert!(matches!(
            h.next(Instant::now() + 60 * GIVE_UP),
            Next::Wait(_)
        ));
    }

    #[test]
    fn a_clock_that_steps_back_does_not_panic() {
        let (mut h, t) = sent(Receipts::Reported);
        h.collected(t + 100 * MS);
        assert_eq!(h.next(t), Next::Wait(QUIET));
    }
}

// The macOS rules that need no Mac are tested on every system.
#[cfg(all(test, not(target_os = "macos")))]
#[path = "macos/rules.rs"]
mod macos_rules;
