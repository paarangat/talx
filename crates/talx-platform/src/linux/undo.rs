//! "Scratch that": how to take back what Talx just wrote.

use super::chord::Chord;
use parking_lot::Mutex;

/// More than this many presses of Backspace is slow and alarming to watch.
const MOST_BACKSPACES: usize = 300;

/// The last text Talx wrote. `app` is whatever identifies the place again: a window on X11, an
/// app on Wayland.
#[derive(Clone, Debug, PartialEq)]
pub struct Written<A> {
    pub app: A,
    pub terminal: bool,
    /// Typed key by key rather than pasted.
    pub typed: bool,
    pub sent: bool,
    simple_chars: Option<usize>,
}

#[derive(Debug, PartialEq)]
pub struct Undo {
    pub chord: Chord,
    pub times: usize,
}

impl<A> Written<A> {
    pub fn new(app: A, terminal: bool, typed: bool, text: &str, sent: bool) -> Self {
        Self { app, terminal, typed, sent, simple_chars: simple_chars(text) }
    }

    /// `None` when nothing we can press takes back exactly this text.
    pub fn undo(&self) -> Option<Undo> {
        if self.sent {
            return None;
        }
        if !self.terminal && !self.typed {
            return Some(Undo { chord: Chord::UNDO, times: 1 });
        }
        // Terminals have no undo, and apps group typed letters as they please.
        self.simple_chars.map(|times| Undo { chord: Chord::BACKSPACE, times })
    }
}

/// How often Backspace has to be pressed, if one press surely removes one character. In many
/// scripts a character is made of several code points and apps disagree on what Backspace does.
fn simple_chars(text: &str) -> Option<usize> {
    let count = text.chars().count();
    let simple = text.chars().all(|c| !c.is_control() && c < '\u{300}');
    (simple && (1..=MOST_BACKSPACES).contains(&count)).then_some(count)
}

/// Remembers one [`Written`], and hands it out once.
pub struct Last<A>(Mutex<Option<Written<A>>>);

impl<A> Last<A> {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub fn set(&self, written: Option<Written<A>>) {
        *self.0.lock() = written;
    }

    pub fn take(&self) -> Option<Written<A>> {
        self.0.lock().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn undo(terminal: bool, typed: bool, text: &str, sent: bool) -> Option<(Chord, usize)> {
        Written::new((), terminal, typed, text, sent).undo().map(|u| (u.chord, u.times))
    }

    #[test]
    fn only_what_can_be_taken_back_exactly_is_taken_back() {
        assert_eq!(undo(false, false, "नमस्ते\nline two", false), Some((Chord::UNDO, 1)));
        assert_eq!(undo(true, false, "git status", false), Some((Chord::BACKSPACE, 10)));
        assert_eq!(undo(false, true, "Größe", false), Some((Chord::BACKSPACE, 5)));
        assert_eq!(undo(true, false, "नमस्ते", false), None);
        assert_eq!(undo(true, false, "one\ntwo", false), None);
        assert_eq!(undo(true, false, &"a".repeat(1000), false), None);
        // Enter was pressed, so the message is gone.
        assert_eq!(undo(false, false, "hello", true), None);
    }
}
