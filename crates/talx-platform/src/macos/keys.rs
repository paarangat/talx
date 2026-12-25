//! Pressing keys in the app in front.
// The search for a key in the current layout is adapted from Handy
// (https://github.com/cjpais/Handy), MIT, Copyright (c) 2025 CJ Pais.

use super::rules::Activity;
use crate::paste::{HOLD_MODIFIER, RELEASE_MODIFIERS};
use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGEventType,
};
use std::ptr::NonNull;
use std::thread::sleep;
use std::time::{Duration, Instant};

const COMMAND: u16 = 55;
const RETURN: u16 = 36;

/// Quicker than this, some apps lose characters.
const BETWEEN_TYPED_KEYS: Duration = Duration::from_micros(1500);

/// A key to press together with Command, and where it is on an American keyboard.
#[derive(Clone, Copy)]
pub enum Shortcut {
    Copy,
    Paste,
    Undo,
}

impl Shortcut {
    fn letter(self) -> u16 {
        u16::from(match self {
            Self::Copy => b'c',
            Self::Paste => b'v',
            Self::Undo => b'z',
        })
    }

    fn american_key(self) -> u16 {
        match self {
            Self::Copy => 8,
            Self::Paste => 9,
            Self::Undo => 6,
        }
    }

    /// The physical key for this shortcut in the current keyboard layout: on Dvorak or French
    /// keyboards the letters are elsewhere. Call on the main thread.
    pub fn key(self) -> u16 {
        key_for(self.letter()).unwrap_or(self.american_key())
    }
}

/// Presses Command with `key`. False when macOS did not even create the events.
#[must_use]
pub fn press_with_command(key: u16, tap: CGEventTapLocation) -> bool {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
    let command = CGEventFlags::MaskCommand;
    let events = (
        event(source.as_deref(), COMMAND, true, command),
        event(source.as_deref(), key, true, command),
        event(source.as_deref(), key, false, command),
        event(source.as_deref(), COMMAND, false, CGEventFlags::empty()),
    );
    let (Some(hold), Some(down), Some(up), Some(release)) = events else {
        return false;
    };
    for event in [&hold, &down, &up] {
        CGEvent::post(tap, Some(event));
    }
    // Some apps look at the keyboard itself, a moment after the event reached them.
    sleep(HOLD_MODIFIER);
    CGEvent::post(tap, Some(&release));
    true
}

#[must_use]
pub fn press_return(shift: bool, tap: CGEventTapLocation) -> bool {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
    let flags = if shift {
        CGEventFlags::MaskShift
    } else {
        CGEventFlags::empty()
    };
    let down = event(source.as_deref(), RETURN, true, flags);
    let up = event(source.as_deref(), RETURN, false, flags);
    post_both(down, up, tap)
}

/// Types text that fits in one key press, whatever keys the layout has.
#[must_use]
pub fn type_text(text: &str, tap: CGEventTapLocation) -> bool {
    let units: Vec<u16> = text.encode_utf16().collect();
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
    let make = |down| {
        let event = event(source.as_deref(), 0, down, CGEventFlags::empty())?;
        // SAFETY: pointer and length describe `units`, which macOS copies during the call.
        unsafe {
            CGEvent::keyboard_set_unicode_string(Some(&event), units.len() as _, units.as_ptr())
        };
        Some(event)
    };
    post_both(make(true), make(false), tap)
}

fn post_both(
    down: Option<CFRetained<CGEvent>>,
    up: Option<CFRetained<CGEvent>>,
    tap: CGEventTapLocation,
) -> bool {
    let (Some(down), Some(up)) = (down, up) else {
        return false;
    };
    CGEvent::post(tap, Some(&down));
    sleep(BETWEEN_TYPED_KEYS);
    CGEvent::post(tap, Some(&up));
    sleep(BETWEEN_TYPED_KEYS);
    true
}

/// The flags are always set, or macOS would mix in whatever the user happens to hold.
fn event(
    source: Option<&CGEventSource>,
    key: u16,
    down: bool,
    flags: CGEventFlags,
) -> Option<CFRetained<CGEvent>> {
    let event = CGEvent::new_keyboard_event(source, key, down)?;
    CGEvent::set_flags(Some(&event), flags);
    Some(event)
}

/// Waits until the user let go of the shortcut that ended the dictation: with Shift still held,
/// a paste may become "paste without formatting" or nothing at all.
pub fn wait_for_release() {
    let held = CGEventFlags::MaskShift
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate
        | CGEventFlags::MaskCommand;
    let started = Instant::now();
    while CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState).intersects(held)
        && started.elapsed() < RELEASE_MODIFIERS
    {
        sleep(Duration::from_millis(10));
    }
}

/// What the user did on the real keyboard and mouse. Keys that Talx presses do not count here,
/// and neither do repeats, because only releases are counted.
pub fn activity() -> Activity {
    let count =
        |kind| CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, kind);
    Activity {
        keys: count(CGEventType::KeyUp),
        clicks: count(CGEventType::LeftMouseDown),
    }
}

// ───────────────────────────── Keyboard layout ─────────────────────────────

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut CFType;
    fn TISGetInputSourceProperty(source: *const CFType, key: *const CFString) -> *const CFData;
    static kTISPropertyUnicodeKeyLayoutData: *const CFString;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        key: u16,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_keys: *mut u32,
        room: usize,
        length: *mut usize,
        characters: *mut u16,
    ) -> i32;
}

/// Finds the key that gives `letter` while Command is held. Command matters: many layouts, like
/// Russian or "Dvorak - QWERTY Command", switch back to American letters for shortcuts.
fn key_for(letter: u16) -> Option<u16> {
    const DISPLAY: u16 = 3;
    const COMMAND_HELD: u32 = 1;
    const NO_DEAD_KEYS: u32 = 1;

    // SAFETY: returns a reference that is ours to release, or null.
    let source = NonNull::new(unsafe { TISCopyCurrentKeyboardLayoutInputSource() })?;
    // SAFETY: as above; `CFRetained` releases it.
    let source = unsafe { CFRetained::from_raw(source) };
    // SAFETY: `source` is alive for the whole function and owns what is returned.
    let layout =
        unsafe { TISGetInputSourceProperty(&*source, kTISPropertyUnicodeKeyLayoutData).as_ref()? };
    let layout = layout.byte_ptr();
    if layout.is_null() {
        return None;
    }
    // SAFETY: takes nothing.
    let keyboard_type = u32::from(unsafe { LMGetKbdType() });

    (0..128).find(|&key| {
        let mut dead_keys = 0;
        let mut characters = [0u16; 4];
        let mut length = 0;
        // SAFETY: `layout` is alive because `source` is. The other pointers are to locals of the
        // stated size.
        let status = unsafe {
            UCKeyTranslate(
                layout,
                key,
                DISPLAY,
                COMMAND_HELD,
                keyboard_type,
                NO_DEAD_KEYS,
                &mut dead_keys,
                characters.len(),
                &mut length,
                characters.as_mut_ptr(),
            )
        };
        status == 0 && length == 1 && characters[0] == letter
    })
}
