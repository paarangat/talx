//! Wayland, where no program may look at another one or press keys for the user. What works
//! depends on small helpers the user may have installed; without them the text is copied and the
//! app says so.

mod clipboard;
mod compositor;
mod keys;
#[cfg(test)]
mod tests;

use super::apps;
use super::chord::Chord;
use super::session::{Desktop, Session};
use super::undo::{Last, Written};
use crate::paste::{Handover, Next, Receipts};
use crate::{Insert, Inserted};
use clipboard::Kind;
use keys::Typer;
use parking_lot::Mutex;
use std::time::{Duration, Instant};
use talx_core::{AppRef, PasteMethod, ProblemKind};

/// On GNOME, copying takes the keyboard away from the app for a moment.
const FOCUS_COMES_BACK: Duration = Duration::from_millis(120);

/// For this long an insert is taken to replace the text that was read by [`selected_text`].
const EDITING: Duration = Duration::from_secs(120);

static LAST: Last<String> = Last::new();
static SELECTION_READ: Mutex<Option<Instant>> = Mutex::new(None);

pub fn copy(text: &str) -> bool {
    clipboard::write(Kind::Clipboard, text, false)
}

pub fn clipboard_text() -> Option<String> {
    clipboard::read_text(Kind::Clipboard)
}

/// Whether anything installed can press the paste shortcut here.
pub fn can_type(session: &Session) -> bool {
    !keys::usable(session).is_empty()
}

/// Sway and Hyprland tell; GNOME, KDE and the others keep it to themselves.
pub fn frontmost_app(session: &Session) -> Option<AppRef> {
    compositor::front(session)
}

pub fn running_apps(session: &Session) -> Vec<AppRef> {
    compositor::running(session)
}

/// Selecting text already offers it to everybody. We do not press Ctrl+C where we cannot see
/// whether the app is a terminal.
pub fn selected_text() -> Option<String> {
    let text = clipboard::read_text(Kind::Primary).filter(|text| !text.is_empty())?;
    *SELECTION_READ.lock() = Some(Instant::now());
    Some(text)
}

pub fn insert(session: &Session, request: &Insert) -> Inserted {
    LAST.set(None);
    let editing = SELECTION_READ.lock().take().is_some_and(|at| at.elapsed() < EDITING);
    if request.method == PasteMethod::CopyOnly {
        return Inserted::Copied((!copy(&request.text)).then_some(ProblemKind::PasteBlocked));
    }
    let typers = keys::usable(session);
    let app = compositor::front(session);
    let inserted = match request.method {
        PasteMethod::Type if typers.contains(&Typer::Wtype) => {
            keys::type_text(&request.text).then_some(Inserted::Typed)
        }
        // The other helpers press keys by position and would mix up letters on many layouts.
        _ => paste(session, app.as_ref(), &typers, editing, request).then_some(Inserted::Pasted),
    };
    let Some(inserted) = inserted else {
        copy(&request.text);
        return Inserted::Copied(Some(ProblemKind::PasteBlocked));
    };
    let sent = request.press_enter && keys::press(&typers, Chord::ENTER);
    LAST.set(app.map(|app| {
        let terminal = apps::is_terminal(&app.id);
        Written::new(app.id, terminal, inserted == Inserted::Typed, &request.text, sent)
    }));
    inserted
}

fn paste(session: &Session, app: Option<&AppRef>, typers: &[Typer], editing: bool, request: &Insert) -> bool {
    if typers.is_empty() {
        return false;
    }
    let chord = match app {
        Some(app) => apps::paste_chord(&app.id),
        // Offering text as "selected" makes apps drop the selection that is about to be replaced.
        None if editing => Chord::PASTE,
        None => Chord::SHIFT_INSERT,
    };
    let kinds: &[Kind] =
        if chord == Chord::SHIFT_INSERT { &[Kind::Clipboard, Kind::Primary] } else { &[Kind::Clipboard] };
    let before: Vec<_> = match request.restore_clipboard {
        true => kinds.iter().map(|kind| (*kind, clipboard::save(*kind))).collect(),
        false => Vec::new(),
    };
    // Not every desktop has the second kind. Apps, unlike terminals, do without.
    let offered: Vec<bool> =
        kinds.iter().map(|kind| clipboard::write(*kind, &request.text, request.restore_clipboard)).collect();
    if !offered[0] {
        return false;
    }
    if session.desktop == Desktop::Gnome {
        std::thread::sleep(FOCUS_COMES_BACK);
    }
    let mut handover = Handover::new(Receipts::Unavailable);
    handover.shortcut_sent(Instant::now());
    if !keys::press(typers, chord) {
        handover.shortcut_failed();
    }
    let next = loop {
        match handover.next(Instant::now()) {
            Next::Wait(time) => std::thread::sleep(time),
            next => break next,
        }
    };
    if next == Next::KeepText {
        return false;
    }
    for (kind, before) in before {
        // Unless the user has copied something else in the meantime.
        if clipboard::read_text(kind).as_deref() == Some(request.text.as_str()) {
            clipboard::restore(kind, before);
        }
    }
    true
}

pub fn undo_insert(session: &Session) -> bool {
    let Some(last) = LAST.take() else { return false };
    // Only where we can see that it is still the same app.
    let same_app = compositor::front(session).is_some_and(|app| app.id == last.app);
    let Some(undo) = last.undo().filter(|_| same_app) else { return false };
    let typers = keys::usable(session);
    (0..undo.times).all(|_| keys::press(&typers, undo.chord))
}
