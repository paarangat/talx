//! Puts text where the cursor is, and takes it away again.

use super::apps::{self, Target};
use super::keys::{self, HeldPaste};
use super::window::ClipboardWindow;
use super::{clipboard, os, rules, uia};
use crate::paste::{GIVE_UP, HOLD_MODIFIER, Handover, Next, RELEASE_MODIFIERS, Receipts};
use crate::{Insert, Inserted};
use parking_lot::Mutex;
use std::time::{Duration, Instant};
use talx_core::{PasteMethod, ProblemKind};

/// Whoever uses the clipboard and the keyboard waits for their turn.
pub static TURN: Mutex<()> = Mutex::new(());

static LAST: Mutex<Option<Last>> = Mutex::new(None);

/// How to take back the previous insert.
struct Last {
    window: isize,
    how: TakeBack,
}

#[derive(Clone, Copy)]
enum TakeBack {
    CtrlZ,
    Backspaces(usize),
}

pub fn insert(request: &Insert) -> Inserted {
    let _turn = TURN.lock();
    *LAST.lock() = None;
    // Everything below has its own limits. This one is for an app or a driver that hangs inside a
    // call to Windows; typing takes less than a millisecond per letter.
    let longest =
        GIVE_UP + Duration::from_secs(5) + Duration::from_millis(request.text.len() as u64);
    let job = request.clone();
    os::within(longest, move || run(&job))
        .unwrap_or_else(|| copied(&request.text, Some(ProblemKind::PasteBlocked)))
}

pub fn undo_insert() -> bool {
    let _turn = TURN.lock();
    let Some(last) = LAST.lock().take() else {
        return false;
    };
    let is_there = || apps::target().is_some_and(|t| t.window.0 as isize == last.window);
    if !is_there() {
        return false;
    }
    keys::wait_released(RELEASE_MODIFIERS);
    is_there()
        && match last.how {
            TakeBack::CtrlZ => keys::undo(),
            TakeBack::Backspaces(times) => keys::backspace(times),
        }
}

fn run(request: &Insert) -> Inserted {
    let text = &request.text;
    if request.method == PasteMethod::CopyOnly {
        return copied(text, None);
    }
    let target = match ready() {
        Ok(target) => target,
        Err(problem) => return copied(text, Some(problem)),
    };
    let pasted = (request.method == PasteMethod::Paste)
        .then(|| paste(request, &target))
        .flatten();
    let done = pasted.unwrap_or_else(|| type_text(text, &target));
    if matches!(done, Inserted::Copied(_)) {
        return done;
    }
    if !request.press_enter {
        *LAST.lock() = take_back(&done, text, &target);
    } else if target.is_in_front() {
        keys::enter();
    }
    done
}

/// Waits until the keyboard is free. Says where the text goes, or why it cannot go there.
fn ready() -> Result<Target, ProblemKind> {
    // The app in front may change while we wait.
    for _ in 0..3 {
        let target = apps::target().ok_or(ProblemKind::PasteBlocked)?;
        if apps::refuses_our_keys(&target) {
            return Err(ProblemKind::ElevatedWindow);
        }
        let password = (!target.is_terminal()).then(uia::is_password);
        keys::wait_released(RELEASE_MODIFIERS);
        if password.and_then(uia::Answer::wait) == Some(true) {
            return Err(ProblemKind::SecureField);
        }
        if target.is_in_front() {
            return Ok(target);
        }
    }
    Err(ProblemKind::PasteBlocked)
}

/// `None` when the clipboard is not to be had.
fn paste(request: &Insert, target: &Target) -> Option<Inserted> {
    let window = ClipboardWindow::open(&request.text)?;
    let old = clipboard::offer(window.handle())?;
    let mut handover = Handover::new(Receipts::Reported);
    // Whoever asks before the shortcut is a clipboard manager. After it Windows has the text and
    // no longer tells us who reads it.
    window.serve(Duration::ZERO);
    if window.take_read().is_some() {
        handover = Handover::new(Receipts::Unavailable);
    }
    let sent = Instant::now();
    handover.shortcut_sent(sent);
    let mut held = HeldPaste::press(rules::paste_keys(&target.exe));
    if held.is_none() {
        handover.shortcut_failed();
    }
    loop {
        if let Some(read) = window.take_read() {
            if target.is_reader(read.by) {
                handover.collected(read.at);
            } else {
                handover = Handover::new(Receipts::Unavailable);
                handover.shortcut_sent(sent);
            }
        }
        if window.was_replaced() {
            handover.replaced();
        }
        let now = Instant::now();
        let hold = HOLD_MODIFIER.saturating_sub(now.saturating_duration_since(sent));
        if handover.was_collected() || hold.is_zero() {
            held = None;
        }
        match handover.next(now) {
            Next::Wait(time) => window.serve(if held.is_some() { time.min(hold) } else { time }),
            Next::Restore => {
                // When this fails, our text stays on the clipboard. Nothing better is possible.
                if request.restore_clipboard {
                    clipboard::restore(Some(window.handle()), &old);
                } else {
                    clipboard::copy(&request.text);
                }
                return Some(Inserted::Pasted);
            }
            Next::KeepText => {
                return Some(copied(&request.text, Some(ProblemKind::PasteBlocked)));
            }
            Next::HandsOff => return Some(Inserted::Pasted),
        }
    }
}

fn type_text(text: &str, target: &Target) -> Inserted {
    if keys::type_strokes(&rules::strokes(text, rules::enter_sends(&target.exe))) {
        Inserted::Typed
    } else {
        copied(text, Some(ProblemKind::PasteBlocked))
    }
}

fn copied(text: &str, problem: Option<ProblemKind>) -> Inserted {
    let problem = if clipboard::copy(text) {
        problem
    } else {
        Some(ProblemKind::PasteBlocked)
    };
    Inserted::Copied(problem)
}

fn take_back(done: &Inserted, text: &str, target: &Target) -> Option<Last> {
    let is_terminal = target.is_terminal();
    if is_terminal && text.contains('\n') {
        // The first line has already run.
        return None;
    }
    let how = if *done == Inserted::Pasted && !is_terminal {
        TakeBack::CtrlZ
    } else {
        TakeBack::Backspaces(rules::backspaces(text))
    };
    Some(Last {
        window: target.window.0 as isize,
        how,
    })
}
