//! TextEdit, and somebody typing on a Mac.

use objc2_core_foundation::{kCFRunLoopDefaultMode, CFRunLoop};
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventTapLocation};
use std::path::Path;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

pub const EDITOR: &str = "com.apple.TextEdit";

pub struct Editor;

pub fn open(file: &Path) -> std::io::Result<Editor> {
    Command::new("open").args(["-a", "TextEdit"]).arg(file).status()?;
    Ok(Editor)
}

pub fn close(_: Editor) {
    let _ = Command::new("pkill").args(["-x", "TextEdit"]).status();
}

/// Lets macOS collect the text and say which app is in front.
pub fn serve(time: Duration) {
    // SAFETY: a constant string of the framework.
    let mode = unsafe { kCFRunLoopDefaultMode };
    CFRunLoop::run_in_mode(mode, time.as_secs_f64(), false);
    // Without anything to serve it returns at once.
    sleep(time);
}

pub fn press(keys: &str) {
    const A: u16 = 0;
    const COMMAND: u16 = 55;
    const RIGHT_CONTROL: u16 = 62;
    /// The bit that tells the right Control key from the left one.
    const ON_THE_RIGHT: u64 = 0x2000;
    let nothing = CGEventFlags::empty();
    match keys {
        "select-all" => {
            for (key, down, flags) in [
                (COMMAND, true, CGEventFlags::MaskCommand),
                (A, true, CGEventFlags::MaskCommand),
                (A, false, CGEventFlags::MaskCommand),
                (COMMAND, false, nothing),
            ] {
                post(key, down, flags);
            }
        }
        "hold-right-ctrl" => {
            post(RIGHT_CONTROL, true, CGEventFlags(CGEventFlags::MaskControl.0 | ON_THE_RIGHT));
            sleep(Duration::from_millis(600));
            post(RIGHT_CONTROL, false, nothing);
        }
        other => panic!("nobody taught this program to press {other}"),
    }
}

fn post(key: u16, down: bool, flags: CGEventFlags) {
    let event = CGEvent::new_keyboard_event(None, key, down);
    CGEvent::set_flags(event.as_deref(), flags);
    CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
    sleep(Duration::from_millis(20));
}
