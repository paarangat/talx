//! Single-key triggers: Right Option, Fn, a mouse button. The normal global-shortcut API cannot
//! express these.
//!
//! Each system has a *source* that reports raw presses ([`Raw`]) through a [`Sink`]:
//! `system::trigger_source(sink) -> Option<Handle>`. Everything that needs thinking happens here,
//! on a thread of its own, so the source can return to the system at once.

use crate::system;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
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
    Armed {
        id: u32,
    },
    /// Still down after 250 ms, or released quickly on its own. Now it counts.
    Down {
        id: u32,
    },
    Up {
        id: u32,
    },
    /// Another key followed within 250 ms: it was typing, not a trigger. Forget the capture.
    Dropped {
        id: u32,
    },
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
            Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => {
                // Whatever is held ends here, so no recording is left running.
                machine.set(vec![]).into_iter().for_each(on);
                return;
            }
        };
        events.into_iter().for_each(&on);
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

/// What a source reports. Repeats from holding a key may be passed on; they are ignored here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // Not every system has something to say for each of these.
pub(crate) enum Raw {
    /// One of the trigger keys, whether or not it is in use.
    Down(TriggerKey),
    Up(TriggerKey),
    /// Any other key went down. Which one stays with the source. Leave out the Ctrl that Windows
    /// makes up for AltGr.
    Other,
    /// Releases may have been missed (screen locked, tap switched off): count all keys as released.
    Lost,
}

/// Where a source sends its reports. Cheap enough to call inside a system callback.
#[derive(Clone)]
pub(crate) struct Sink(Sender<Msg>);

impl Sink {
    pub(crate) fn send(&self, raw: Raw) {
        let _ = self.0.send(Msg::Raw(raw, Instant::now()));
    }
}

/// A running listener. Dropping it stops it.
pub(crate) trait Source: Send + Sync {
    /// The keys that are in use from now on. A source may use this to listen to less.
    fn watch(&self, _keys: &[TriggerKey]) {}
}

pub(crate) type Handle = Box<dyn Source>;

enum Msg {
    Raw(Raw, Instant),
    Set(Vec<(u32, TriggerKey)>),
    Stop,
}

// ───────────────────────────── The rules ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// May still turn out to be typing.
    Armed,
    /// Counts; `Down` was sent.
    Counting,
    /// Was typing. Waits for the release so that repeats do not start it again.
    Spent,
}

#[derive(Debug)]
struct Held {
    id: u32,
    key: TriggerKey,
    phase: Phase,
    since: Instant,
    /// The last press or repeat.
    seen: Instant,
}

impl Held {
    /// What to say when this ends without a proper release.
    fn end(&self) -> Option<Trigger> {
        match self.phase {
            Phase::Armed => Some(Trigger::Dropped { id: self.id }),
            Phase::Counting => Some(Trigger::Up { id: self.id }),
            Phase::Spent => None,
        }
    }
}

/// Turns raw presses into triggers. Has no clock, so every rule can be tested.
#[derive(Default)]
struct Machine {
    keys: Vec<(u32, TriggerKey)>,
    held: Vec<Held>,
}

impl Machine {
    /// When [`Machine::advance`] has something to do next.
    fn deadline(&self) -> Option<Instant> {
        let armed = self.held.iter().filter(|h| h.phase == Phase::Armed);
        armed.map(|h| h.since + TYPING_WINDOW).min()
    }

    fn set(&mut self, keys: Vec<(u32, TriggerKey)>) -> Vec<Trigger> {
        self.keys = keys;
        let keys = &self.keys;
        let gone = self.held.extract_if(.., |h| !keys.contains(&(h.id, h.key)));
        gone.filter_map(|h| h.end()).collect()
    }

    fn advance(&mut self, now: Instant) -> Vec<Trigger> {
        let due = self
            .held
            .iter_mut()
            .filter(|h| h.phase == Phase::Armed && now >= h.since + TYPING_WINDOW);
        due.map(|h| {
            h.phase = Phase::Counting;
            Trigger::Down { id: h.id }
        })
        .collect()
    }

    fn feed(&mut self, raw: Raw, at: Instant) -> Vec<Trigger> {
        let mut out = self.advance(at);
        match raw {
            Raw::Down(key) => {
                self.typing(Some(key), &mut out);
                self.pressed(key, at, &mut out);
            }
            Raw::Up(key) => self.released(key, &mut out),
            Raw::Other => self.typing(None, &mut out),
            Raw::Lost => out.extend(self.held.drain(..).filter_map(|h| h.end())),
        }
        out
    }

    /// Another key went down, so whatever is armed was the start of a character or a shortcut.
    fn typing(&mut self, pressed: Option<TriggerKey>, out: &mut Vec<Trigger>) {
        for h in &mut self.held {
            if h.phase == Phase::Armed && Some(h.key) != pressed {
                h.phase = Phase::Spent;
                out.push(Trigger::Dropped { id: h.id });
            }
        }
    }

    fn pressed(&mut self, key: TriggerKey, at: Instant, out: &mut Vec<Trigger>) {
        if let Some(i) = self.held.iter().position(|h| h.key == key) {
            let silence = at.saturating_duration_since(self.held[i].seen);
            // Mouse buttons do not repeat.
            if !key.is_mouse() && silence < LONGEST_REPEAT_GAP {
                self.held[i].seen = at;
                return;
            }
            // Pressed again without a release in between: the release was lost.
            out.extend(self.held.remove(i).end());
        }
        let Some(&(id, _)) = self.keys.iter().find(|(_, k)| *k == key) else {
            return;
        };
        out.push(Trigger::Armed { id });
        let mut phase = Phase::Armed;
        if key.is_mouse() {
            // Nobody types an accent with a mouse button, so there is nothing to wait for.
            phase = Phase::Counting;
            out.push(Trigger::Down { id });
        }
        self.held.push(Held {
            id,
            key,
            phase,
            since: at,
            seen: at,
        });
    }

    fn released(&mut self, key: TriggerKey, out: &mut Vec<Trigger>) {
        let Some(i) = self.held.iter().position(|h| h.key == key) else {
            return;
        };
        let Held { id, phase, .. } = self.held.remove(i);
        match phase {
            Phase::Armed => out.extend([Trigger::Down { id }, Trigger::Up { id }]),
            Phase::Counting => out.push(Trigger::Up { id }),
            Phase::Spent => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Trigger::{Armed, Down, Dropped, Up};
    use super::*;
    use TriggerKey::{Mouse4, RightAlt, RightCtrl};

    /// Feeds (milliseconds, event) pairs and returns everything that came out.
    fn play(script: &[(u64, Raw)]) -> Vec<Trigger> {
        let mut m = Machine::default();
        m.set(vec![(1, RightAlt), (2, RightCtrl), (3, Mouse4)]);
        let start = Instant::now();
        let feed = |&(ms, raw): &(u64, Raw)| m.feed(raw, start + Duration::from_millis(ms));
        script.iter().flat_map(feed).collect()
    }

    #[test]
    fn holding_counts_after_the_typing_window() {
        let mut m = Machine::default();
        m.set(vec![(1, RightAlt)]);
        let t = Instant::now();
        assert_eq!(m.feed(Raw::Down(RightAlt), t), [Armed { id: 1 }]);
        let due = m.deadline().unwrap();
        assert_eq!(due, t + TYPING_WINDOW);
        assert_eq!(m.advance(due - Duration::from_millis(1)), []);
        assert_eq!(m.advance(due), [Down { id: 1 }]);
        assert_eq!(m.deadline(), None);
        assert_eq!(
            m.feed(Raw::Up(RightAlt), t + 8 * TYPING_WINDOW),
            [Up { id: 1 }]
        );
    }

    #[test]
    fn a_quick_tap_on_its_own_counts() {
        let out = play(&[(0, Raw::Down(RightAlt)), (60, Raw::Up(RightAlt))]);
        assert_eq!(out, [Armed { id: 1 }, Down { id: 1 }, Up { id: 1 }]);
    }

    #[test]
    fn an_accent_is_typing_even_when_the_key_stays_down() {
        let out = play(&[
            (0, Raw::Down(RightAlt)),
            (90, Raw::Other),
            (120, Raw::Other),
            (500, Raw::Down(RightAlt)),
            (900, Raw::Up(RightAlt)),
        ]);
        assert_eq!(out, [Armed { id: 1 }, Dropped { id: 1 }]);
    }

    #[test]
    fn a_key_after_the_window_does_not_end_a_recording() {
        // The report is late, but its time says the key came after the window.
        let out = play(&[
            (0, Raw::Down(RightAlt)),
            (300, Raw::Other),
            (900, Raw::Up(RightAlt)),
        ]);
        assert_eq!(out, [Armed { id: 1 }, Down { id: 1 }, Up { id: 1 }]);
    }

    #[test]
    fn typing_before_the_press_does_not_matter() {
        let out = play(&[
            (0, Raw::Other),
            (10, Raw::Down(RightAlt)),
            (60, Raw::Up(RightAlt)),
        ]);
        assert_eq!(out, [Armed { id: 1 }, Down { id: 1 }, Up { id: 1 }]);
    }

    #[test]
    fn repeats_are_not_new_presses() {
        let mut script = vec![(0, Raw::Down(RightAlt))];
        script.extend((0..200).map(|i| (1000 + i * 33, Raw::Down(RightAlt))));
        script.push((8000, Raw::Up(RightAlt)));
        assert_eq!(
            play(&script),
            [Armed { id: 1 }, Down { id: 1 }, Up { id: 1 }]
        );
    }

    #[test]
    fn a_lost_release_is_noticed_at_the_next_press() {
        let out = play(&[
            (0, Raw::Down(RightAlt)),
            (5000, Raw::Down(RightAlt)),
            (5050, Raw::Up(RightAlt)),
        ]);
        let once = [Armed { id: 1 }, Down { id: 1 }, Up { id: 1 }];
        assert_eq!(out, [once.clone(), once].concat());
    }

    #[test]
    fn locking_the_screen_ends_what_is_held() {
        assert_eq!(
            play(&[(0, Raw::Down(RightAlt)), (400, Raw::Lost)]).last(),
            Some(&Up { id: 1 })
        );
        let early = play(&[
            (0, Raw::Down(RightAlt)),
            (100, Raw::Lost),
            (200, Raw::Up(RightAlt)),
        ]);
        assert_eq!(early, [Armed { id: 1 }, Dropped { id: 1 }]);
    }

    #[test]
    fn two_modifiers_together_are_a_shortcut() {
        // Right Alt is dropped; Right Ctrl waits its own turn and is dropped by the letter.
        let out = play(&[
            (0, Raw::Down(RightAlt)),
            (50, Raw::Down(RightCtrl)),
            (100, Raw::Other),
        ]);
        assert_eq!(
            out,
            [
                Armed { id: 1 },
                Dropped { id: 1 },
                Armed { id: 2 },
                Dropped { id: 2 }
            ]
        );
    }

    #[test]
    fn a_trigger_key_that_is_not_in_use_is_just_another_key() {
        let out = play(&[
            (0, Raw::Down(RightAlt)),
            (50, Raw::Down(TriggerKey::RightShift)),
        ]);
        assert_eq!(out, [Armed { id: 1 }, Dropped { id: 1 }]);
    }

    #[test]
    fn mouse_buttons_count_at_once_and_typing_does_not_stop_them() {
        let out = play(&[
            (0, Raw::Down(Mouse4)),
            (50, Raw::Other),
            (90, Raw::Up(Mouse4)),
        ]);
        assert_eq!(out, [Armed { id: 3 }, Down { id: 3 }, Up { id: 3 }]);
    }

    #[test]
    fn changing_the_keys_ends_what_is_held() {
        let mut m = Machine::default();
        m.set(vec![(1, RightAlt), (3, Mouse4)]);
        m.feed(Raw::Down(Mouse4), Instant::now());
        m.feed(Raw::Down(RightAlt), Instant::now());
        assert_eq!(m.set(vec![(3, Mouse4)]), [Dropped { id: 1 }]);
        assert_eq!(m.set(vec![(4, Mouse4)]), [Up { id: 3 }]);
    }

    #[test]
    fn the_thread_keeps_time_and_ends_cleanly() {
        let (tx, rx) = channel();
        let (out, seen) = channel();
        let thread = std::thread::spawn(move || run(&rx, move |t| out.send(t).unwrap()));
        tx.send(Msg::Set(vec![(7, RightAlt)])).unwrap();
        let pressed = Instant::now();
        Sink(tx.clone()).send(Raw::Down(RightAlt));
        assert_eq!(seen.recv().unwrap(), Armed { id: 7 });
        assert_eq!(seen.recv().unwrap(), Down { id: 7 });
        assert!(pressed.elapsed() >= TYPING_WINDOW);
        tx.send(Msg::Stop).unwrap();
        assert_eq!(seen.recv().unwrap(), Up { id: 7 });
        thread.join().unwrap();
    }
}
