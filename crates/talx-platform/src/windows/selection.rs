//! The text that is selected in the app in front.

use super::insert::TURN;
use super::{apps, clipboard, keys, os, rules, uia};
use std::time::{Duration, Instant};

/// People often hold the shortcut that asks for this, so there is no point in waiting long.
const RELEASE: Duration = Duration::from_millis(150);
/// When nothing is selected, the clipboard does not change and we wait for all of this.
const COPY: Duration = Duration::from_millis(500);
/// For an app that hangs inside a call to Windows.
const LONGEST: Duration = Duration::from_secs(3);

pub fn selected_text() -> Option<String> {
    let _turn = TURN.lock();
    let target = apps::target()?;
    if apps::refuses_our_keys(&target) {
        return None;
    }
    match uia::selection().wait() {
        Some(uia::Selection::Text(text)) => return Some(rules::from_app(&text)),
        Some(uia::Selection::Password) => return None,
        // Many apps say "nothing" when they mean "ask me some other way".
        Some(uia::Selection::Unknown) | None => {}
    }
    if target.is_terminal() || !target.is_in_front() {
        return None;
    }
    let exe = target.exe;
    os::within(LONGEST, move || copy_out(&exe))?
}

fn copy_out(exe: &str) -> Option<String> {
    // Without a way back, the clipboard is not ours to touch.
    let old = clipboard::keep()?;
    keys::wait_released(RELEASE);
    let before = clipboard::change_count();
    if !keys::copy() {
        return None;
    }
    let sent = Instant::now();
    while clipboard::change_count() == before {
        if sent.elapsed() > COPY {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let text = clipboard::text();
    clipboard::restore(None, &old);
    text.filter(|t| !t.is_empty() && !rules::is_whole_line_copy(exe, t))
}
