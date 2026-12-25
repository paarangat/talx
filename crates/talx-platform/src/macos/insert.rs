//! Putting text where the cursor is, and taking it back.
//!
//! The clipboard is borrowed for a paste: Talx offers the text, presses Command+V, sees the app
//! collect it, and puts back what was there. See [`crate::paste`] for when it is safe to do so.

use super::rules::{self, Activity, Focus, Stroke};
use super::{access, apps, ax, keys, main_thread, pasteboard};
use crate::paste::Next;
use crate::{Insert, Inserted};
use objc2::rc::autoreleasepool;
use objc2_core_graphics::CGEventTapLocation;
use parking_lot::Mutex;
use std::time::{Duration, Instant};
use talx_core::types::{PasteMethod, ProblemKind};

/// How often to look whether the user copied something else in the meantime.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// If nobody collected the text by now, it is worth asking whether there is a text field at all.
const DOUBT_AFTER: Duration = Duration::from_millis(1500);

/// While typing, check every so many key presses that the user is still in the same app.
const STROKES_PER_CHECK: usize = 24;

/// The last text that went into an app, for as long as it can be undone.
static LAST: Mutex<Option<Last>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Last {
    pid: i32,
    activity: Activity,
}

/// Where the text goes, and how to press keys there.
struct Target {
    pid: i32,
    tap: CGEventTapLocation,
}

pub fn insert(request: &Insert) -> Inserted {
    autoreleasepool(|_| {
        let _borrowed = pasteboard::BORROWED.lock();
        *LAST.lock() = None;
        if request.method == PasteMethod::CopyOnly {
            leave_on_clipboard(&request.text);
            return Inserted::Copied(None);
        }
        match deliver(request) {
            Ok((target, inserted)) => {
                let same_app = || apps::front().is_some_and(|app| app.pid == target.pid);
                let entered =
                    request.press_enter && same_app() && keys::press_return(false, target.tap);
                // What was sent off with Enter cannot be undone. And after an empty text, Command+Z
                // would take back something the user wrote.
                if !entered && !request.text.is_empty() {
                    *LAST.lock() = Some(Last {
                        pid: target.pid,
                        activity: keys::activity(),
                    });
                }
                inserted
            }
            Err(problem) => {
                leave_on_clipboard(&request.text);
                Inserted::Copied(Some(problem))
            }
        }
    })
}

/// An empty text would only wipe what the user had copied.
fn leave_on_clipboard(text: &str) {
    if !text.is_empty() && !pasteboard::copy(text) {
        log::error!("could not put the text on the clipboard");
    }
}

fn deliver(request: &Insert) -> Result<(Target, Inserted), ProblemKind> {
    if main_thread::is_current() {
        // Apps collect the text through the main thread, so waiting for them on it never ends.
        log::error!("insert was called on the main thread");
        return Err(ProblemKind::PasteBlocked);
    }
    let app = apps::front().ok_or(ProblemKind::PasteBlocked)?;
    let tap = access::tap_for(app.bundle.as_deref()).ok_or(ProblemKind::PasteBlocked)?;
    // Some terminals switch this on for good, so the cursor in a normal text field is fine.
    if access::secure_input() && ax::focus(app.pid) != Focus::Text {
        return Err(ProblemKind::SecureField);
    }
    let target = Target { pid: app.pid, tap };
    keys::wait_for_release();
    if request.method == PasteMethod::Type || request.text.is_empty() {
        type_out(&request.text, &target)?;
        return Ok((target, Inserted::Typed));
    }
    paste(request, &target)?;
    Ok((target, Inserted::Pasted))
}

fn paste(request: &Insert, target: &Target) -> Result<(), ProblemKind> {
    let progress = pasteboard::Progress::new();
    let (text, keep, theirs) = (
        request.text.clone(),
        request.restore_clipboard,
        progress.clone(),
    );
    let key = main_thread::run(move || {
        pasteboard::offer(text, keep, theirs).then(|| keys::Shortcut::Paste.key())
    });
    let key = key.flatten().ok_or(ProblemKind::PasteBlocked)?;

    let sent_at = Instant::now();
    progress.tell(|h| h.shortcut_sent(sent_at));
    if !keys::press_with_command(key, target.tap) {
        progress.tell(|h| h.shortcut_failed());
    }
    let mut asked = false;
    let outcome = loop {
        {
            let mut handover = progress.handover.lock();
            match handover.next(Instant::now()) {
                Next::Wait(time) => {
                    progress
                        .changed
                        .wait_for(&mut handover, time.min(LOOK_EVERY));
                }
                done => break done,
            }
            if handover.was_collected() {
                continue;
            }
        }
        // The lock is free again here: the main thread needs it to hand the text out.
        if main_thread::run(pasteboard::is_offer_intact) == Some(false) {
            progress.tell(|h| h.replaced());
        }
        if !asked && sent_at.elapsed() > DOUBT_AFTER {
            asked = true;
            if ax::focus(target.pid) == Focus::NotText {
                progress.tell(|h| h.shortcut_failed());
            }
        }
    };
    let arrived = match outcome {
        // The text stays on the clipboard as a normal copy.
        Next::KeepText => false,
        // Something else is on the clipboard: a clipboard manager that took the text over and
        // handed it out itself, or something the user copied, which must not be overwritten.
        Next::Restore | Next::HandsOff | Next::Wait(_) => true,
    };
    main_thread::run(move || pasteboard::settle(arrived && keep));
    if arrived {
        Ok(())
    } else {
        Err(ProblemKind::PasteBlocked)
    }
}

fn type_out(text: &str, target: &Target) -> Result<(), ProblemKind> {
    for (i, stroke) in rules::strokes(text).iter().enumerate() {
        // The rest must not end up in an app the user switched to.
        if i % STROKES_PER_CHECK == 0 && apps::front().map(|app| app.pid) != Some(target.pid) {
            return Err(ProblemKind::PasteBlocked);
        }
        let typed = match stroke {
            Stroke::Text(part) => keys::type_text(part, target.tap),
            // Return alone would send a half-typed chat message.
            Stroke::NewLine => keys::press_return(true, target.tap),
        };
        if !typed {
            return Err(ProblemKind::PasteBlocked);
        }
    }
    Ok(())
}

/// Presses Command+Z once, if that still takes back what Talx inserted.
pub fn undo_insert() -> bool {
    autoreleasepool(|_| {
        let _borrowed = pasteboard::BORROWED.lock();
        let Some(last) = LAST.lock().take() else {
            return false;
        };
        let Some(app) = apps::front().filter(|app| app.pid == last.pid) else {
            return false;
        };
        let Some(tap) = access::tap_for(app.bundle.as_deref()) else {
            return false;
        };
        if !rules::undo_hits_insert(last.activity, keys::activity()) {
            return false;
        }
        keys::wait_for_release();
        let key = main_thread::run(|| keys::Shortcut::Undo.key());
        key.is_some_and(|key| keys::press_with_command(key, tap))
    })
}
