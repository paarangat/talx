//! The text that is selected in the app in front.

use super::ax::{self, Selection};
use super::{access, apps, keys, main_thread, pasteboard, rules};
use objc2::rc::autoreleasepool;
use objc2_core_graphics::CGEventTapLocation;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// How long an app gets to copy. Nothing after this means that nothing is selected.
const COPIED_WITHIN: Duration = Duration::from_millis(500);
/// Between clearing the clipboard and filling it.
const FILLED_WITHIN: Duration = Duration::from_millis(100);
const LOOK_EVERY: Duration = Duration::from_millis(15);

pub fn selected_text() -> Option<String> {
    autoreleasepool(|_| {
        let app = apps::front()?;
        let tap = access::tap_for(app.bundle.as_deref())?;
        if access::secure_input() {
            return None;
        }
        match ax::selection(app.pid) {
            Selection::Text(text) => Some(text),
            Selection::Nothing => None,
            Selection::Unknown => {
                let bundle = app.bundle.unwrap_or_default();
                if rules::is_terminal(&bundle) {
                    return None;
                }
                let text = copy_and_read(tap)?;
                (!text.is_empty() && !rules::is_whole_line_copy(&bundle, &text)).then_some(text)
            }
        }
    })
}

/// Presses Command+C, reads what the app copied, and puts the clipboard back.
fn copy_and_read(tap: CGEventTapLocation) -> Option<String> {
    let _borrowed = pasteboard::BORROWED.lock();
    // If the clipboard may not be read, neither could the copied text be, nor the old one saved.
    let ready = main_thread::run(|| {
        pasteboard::keep().then(|| (pasteboard::change_count(), keys::Shortcut::Copy.key()))
    });
    let (before, key) = ready.flatten()?;
    keys::wait_for_release();
    let changed = || {
        let now = main_thread::run(pasteboard::change_count)?;
        (now != before).then_some(())
    };
    let copied = keys::press_with_command(key, tap) && wait_for(COPIED_WITHIN, changed).is_some();
    if !copied {
        main_thread::run(pasteboard::forget);
        return None;
    }
    let text = wait_for(FILLED_WITHIN, pasteboard::text);
    main_thread::run(|| pasteboard::put_back(pasteboard::change_count()));
    text
}

fn wait_for<T>(time: Duration, mut ready: impl FnMut() -> Option<T>) -> Option<T> {
    let started = Instant::now();
    loop {
        if let Some(found) = ready() {
            return Some(found);
        }
        if started.elapsed() > time {
            return None;
        }
        sleep(LOOK_EVERY);
    }
}
