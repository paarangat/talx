//! Writing into the app in front.

use super::clipboard::{self, Content, Owner, Report};
use super::keys::{Keyboard, Typing};
use super::windows::{front, Active, Front};
use super::{copy, X};
use crate::paste::{Handover, Next, Receipts};
use crate::system::apps;
use crate::system::chord::Chord;
use crate::system::undo::{Last, Written};
use crate::{Insert, Inserted};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use talx_core::{PasteMethod, ProblemKind};
use x11rb::protocol::xproto::{AtomEnum, Window};

/// Some apps, Windows ones above all, let another process read the clipboard for them. That looks
/// the same as a clipboard manager having a look, so it counts only when the app itself has not
/// read anything for this long.
const FOR_SOMEBODY_ELSE: Duration = Duration::from_secs(2);

static LAST: Last<Window> = Last::new();

pub fn insert(request: &Insert) -> Inserted {
    LAST.set(None);
    if request.method == PasteMethod::CopyOnly {
        let copied = copy(&request.text);
        return Inserted::Copied((!copied).then_some(ProblemKind::PasteBlocked));
    }
    match write(request) {
        Some(inserted) => inserted,
        None => {
            copy(&request.text);
            Inserted::Copied(Some(ProblemKind::PasteBlocked))
        }
    }
}

/// `None` when the text did not get there, or not all of it.
fn write(request: &Insert) -> Option<Inserted> {
    let x = X::connect()?;
    let app = match front(&x) {
        Front::App(app) => Some(app),
        Front::Unknown => None,
        Front::Nothing => return None,
    };
    let mut keyboard = Keyboard::open(&x)?;
    keyboard.release_modifiers();

    let typing = match request.method {
        PasteMethod::Type => keyboard.type_text(&request.text, || is_in_front(&x, app.as_ref())),
        PasteMethod::Paste | PasteMethod::CopyOnly => Typing::Impossible,
    };
    let inserted = match typing {
        Typing::Done => Inserted::Typed,
        Typing::Impossible => paste(&x, app.as_ref(), &mut keyboard, request).then_some(Inserted::Pasted)?,
        Typing::Interrupted => return None,
    };
    let sent = request.press_enter && keyboard.press(Chord::ENTER);
    LAST.set(app.map(|app| {
        let terminal = apps::is_terminal(&app.app.id);
        Written::new(app.window, terminal, inserted == Inserted::Typed, &request.text, sent)
    }));
    Some(inserted)
}

fn is_in_front(x: &X, app: Option<&Active>) -> bool {
    match (front(x), app) {
        (Front::App(now), Some(app)) => now.window == app.window,
        (Front::Unknown, None) => true,
        _ => false,
    }
}

fn paste(x: &X, app: Option<&Active>, keyboard: &mut Keyboard, request: &Insert) -> bool {
    let chord = app.map_or(Chord::PASTE, |app| apps::paste_chord(&app.app.id));
    let selection = if chord == Chord::SHIFT_INSERT { AtomEnum::PRIMARY.into() } else { x.atoms.CLIPBOARD };
    let Some(owner) = Owner::get() else { return false };
    let before = request.restore_clipboard.then(|| clipboard::snapshot(x, selection));

    let mut handover = Handover::new(Receipts::Reported);
    let (tx, rx) = mpsc::channel();
    let text = Content::text(x, &request.text);
    let text = if before.is_some() { text.passing(x) } else { text };
    if !owner.offer(x, selection, text, Some(tx)) {
        return false;
    }
    handover.shortcut_sent(Instant::now());
    if !keyboard.press(chord) {
        handover.shortcut_failed();
    }
    let pasted = settle(x, app, handover, &rx);
    if pasted == Next::Restore && owner.owns(selection) {
        match before {
            Some(before) => owner.restore(x, selection, before),
            // The user wants the text on the clipboard, and not only where that terminal looks.
            None if selection != x.atoms.CLIPBOARD => {
                copy(&request.text);
            }
            None => {}
        }
    }
    pasted != Next::KeepText
}

/// Waits until the app has collected the text, or until it is clear that it does not.
fn settle(x: &X, app: Option<&Active>, mut handover: Handover, reports: &Receiver<Report>) -> Next {
    let started = Instant::now();
    let mut stranger = None;
    loop {
        if let Some(at) =
            stranger.filter(|_| !handover.was_collected() && started.elapsed() >= FOR_SOMEBODY_ELSE)
        {
            handover.collected(at);
        }
        let Next::Wait(time) = handover.next(Instant::now()) else {
            return handover.next(Instant::now());
        };
        let time = if stranger.is_some() { time.min(Duration::from_millis(100)) } else { time };
        match reports.recv_timeout(time) {
            Ok(Report::Read { window, at }) => {
                if app.is_none_or(|app| x.client_of(app.window) == x.client_of(window)) {
                    handover.collected(at);
                } else {
                    stranger = Some(at);
                }
            }
            Ok(Report::Replaced) | Err(RecvTimeoutError::Disconnected) => handover.replaced(),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

pub fn undo_insert() -> bool {
    let undone = (|| {
        let last = LAST.take()?;
        let undo = last.undo()?;
        let x = X::connect()?;
        let Front::App(app) = front(&x) else { return None };
        if app.window != last.app {
            return None;
        }
        let mut keyboard = Keyboard::open(&x)?;
        keyboard.release_modifiers();
        (0..undo.times).all(|_| keyboard.press(undo.chord)).then_some(())
    })();
    undone.is_some()
}
