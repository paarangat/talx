//! The text the user has selected.

use super::clipboard::{self, Content, Owner, Report};
use super::keys::Keyboard;
use super::windows::{front, Front};
use super::X;
use crate::system::apps;
use crate::system::chord::Chord;
use std::sync::mpsc;
use std::time::Duration;
use x11rb::protocol::xproto::AtomEnum;

/// How long an app gets to react to Ctrl+C.
const COPY: Duration = Duration::from_millis(700);

pub fn selected_text() -> Option<String> {
    let x = X::connect()?;
    let front = match front(&x) {
        Front::App(active) => active,
        Front::Nothing | Front::Unknown => return None,
    };
    // Selecting text with the mouse or keyboard already offers it to everybody. Only the app in
    // front counts: what is selected in another window is not what the user is looking at.
    let primary = AtomEnum::PRIMARY.into();
    if clipboard::owner(&x, primary).is_some_and(|owner| x.client_of(owner) == x.client_of(front.window)) {
        if let Some(text) = clipboard::read_text(&x, primary).filter(|text| !text.is_empty()) {
            return Some(text);
        }
    }
    // Ctrl+C stops the running program there.
    if apps::is_terminal(&front.app.id) {
        return None;
    }
    copy_and_put_back(&x)
}

fn copy_and_put_back(x: &X) -> Option<String> {
    let clipboard = x.atoms.CLIPBOARD;
    let before = clipboard::snapshot(x, clipboard);
    let mut keyboard = Keyboard::open(x)?;
    // With the clipboard in our hands we hear it the moment the app takes it away.
    let (tx, rx) = mpsc::channel();
    let owner = Owner::get()?;
    if !owner.offer(x, clipboard, Content::default(), Some(tx)) {
        return None;
    }
    keyboard.release_modifiers();
    let copied = keyboard.press(Chord::COPY)
        && std::iter::from_fn(|| rx.recv_timeout(COPY).ok()).any(|report| report == Report::Replaced);
    let text = if copied { clipboard::read_text(x, clipboard) } else { None };
    owner.restore(x, clipboard, before);
    text.filter(|text| !text.is_empty() && !is_whole_line(text))
}

/// With nothing selected, code editors copy the line the cursor is in.
fn is_whole_line(text: &str) -> bool {
    text.strip_suffix('\n').is_some_and(|line| !line.contains('\n'))
}

#[cfg(test)]
mod tests {
    use super::is_whole_line;

    #[test]
    fn a_line_nobody_selected_is_recognised() {
        assert!(is_whole_line("let x = 1;\n"));
        assert!(is_whole_line("let x = 1;\r\n"));
        assert!(!is_whole_line("two\nlines\n"));
        assert!(!is_whole_line("a word"));
    }
}
