//! Single-key triggers: Right Option, Fn, a mouse button. The normal global-shortcut API cannot
//! express these.
//!
//! Each system has a *source* that reports raw presses ([`Raw`]) through a [`Sink`]:
//! `system::trigger_source(sink) -> Option<Handle>`. Everything that needs thinking happens here,
//! on a thread of its own, so the source can return to the system at once.

use crate::system;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Another key this soon after a modifier means typing: Right Alt also writes é, @ and €.
const TYPING_WINDOW: Duration = Duration::from_millis(250);

/// A held modifier repeats at least twice a second, after at most one second (the slowest Windows
/// setting). A second press after a longer silence means the release got lost: the screen was
/// locked, or an administrator prompt was up.
const LONGEST_REPEAT_GAP: Duration = Duration::from_millis(1200);

/// What the listener reports. `id` is whatever was passed to [`Triggers::set`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Key went down. Start capturing, but show nothing yet: it may be the start of an accent.
    Armed { id: u32 },
    /// Still down after 250 ms, or released quickly on its own. Now it counts.
    Down { id: u32 },
    Up { id: u32 },
    /// Another key followed within 250 ms: it was typing, not a trigger. Forget the capture.
    Dropped { id: u32 },
}

pub struct Triggers {
    tx: Sender<Msg>,
    source: Handle,
}

impl Triggers {
    /// Returns `None` when the system does not allow it (macOS without Input Monitoring).
    /// Never swallows or records keys. `on` runs on a thread of its own, one call at a time.
    pub fn start(on: impl Fn(Trigger) + Send + Sync + 'static) -> Option<Self> {
        let (tx, rx) = channel();
        let source = system::trigger_source(Sink(tx.clone()))?;
        std::thread::Builder::new()
            .name("talx-triggers".into())
            .spawn(move || run(&rx, on))
            .ok()?;
        Some(Self { tx, source })
    }

    /// Names from `talx_core::shortcuts::SINGLE_KEYS`. Unknown names are ignored.
    pub fn set(&self, keys: &[(u32, String)]) {
        let watched: Vec<(u32, TriggerKey)> = keys
            .iter()
            .filter_map(|(id, name)| Some((*id, TriggerKey::from_name(name)?)))
            .collect();
        let only_keys: Vec<TriggerKey> = watched.iter().map(|(_, key)| *key).collect();
        self.source.watch(&only_keys);
        let _ = self.tx.send(Msg::Set(watched));
    }
}

impl Drop for Triggers {
    fn drop(&mut self) {
        // A source may keep its sink alive for good, so the end is said out loud.
        let _ = self.tx.send(Msg::Stop);
    }
}

fn run(rx: &Receiver<Msg>, on: impl Fn(Trigger)) {
    let mut machine = Machine::default();
    loop {
        let message = match machine.deadline() {
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
        };
        let events = match message {
            Ok(Msg::Raw(raw, at)) => machine.feed(raw, at),
            Ok(Msg::Set(keys)) => machine.set(keys),
            Err(RecvTimeoutError::Timeout) => machine.advance(Instant::now()),
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => machine.set(vec![]),
        };
        let finished = matches!(message_end(&message), End::Yes);
        events.into_iter().for_each(&on);
        if finished {
            return;
        }
    }
}

// ───────────────────────────── For the systems ─────────────────────────────

/// The keys and buttons that can be a trigger. Right Command is the right Windows key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum TriggerKey {
    RightAlt,
    RightCmd,
    RightCtrl,
    RightShift,
    Fn,
    Mouse3,
    Mouse4,
    Mouse5,
}

impl TriggerKey {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "RightAlt" => Self::RightAlt,
            "RightCmd" => Self::RightCmd,
            "RightCtrl" => Self::RightCtrl,
            "RightShift" => Self::RightShift,
            "Fn" => Self::Fn,
            "Mouse3" => Self::Mouse3,
            "Mouse4" => Self::Mouse4,
            "Mouse5" => Self::Mouse5,
            _ => return None,
        })
    }

    pub(crate) fn is_mouse(self) -> bool {
        matches!(self, Self::Mouse3 | Self::Mouse4 | Self::Mouse5)
    }
}
