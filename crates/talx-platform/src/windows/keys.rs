//! Pressing keys on the user's behalf.

use super::rules::{PasteKeys, Stroke, VK_NOTHING};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, VIRTUAL_KEY,
    VK_BACK, VK_C, VK_CONTROL, VK_INSERT, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL,
    VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_TAB, VK_V, VK_Z,
};

/// Stamped on everything we send, so that our own hook does not mistake it for the user.
pub const OURS: usize = 0x7461_6c78;

const MODIFIERS: [VIRTUAL_KEY; 8] = [
    VK_LCONTROL,
    VK_RCONTROL,
    VK_LSHIFT,
    VK_RSHIFT,
    VK_LMENU,
    VK_RMENU,
    VK_LWIN,
    VK_RWIN,
];

/// Slow apps lose characters when thousands arrive at once.
const TYPE_AT_ONCE: usize = 24;
const TYPE_PAUSE: Duration = Duration::from_millis(3);

/// Waits until the user has let go of Ctrl, Alt, Shift and Win. What is still down after `max` is
/// released by the next thing we send.
pub fn wait_released(max: Duration) {
    let start = Instant::now();
    while start.elapsed() < max && MODIFIERS.into_iter().any(is_down) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A paste shortcut whose modifier is still down. Some computers drop shortcuts that are let go
/// too quickly, so the caller decides how long to keep it.
pub struct HeldPaste(&'static [VIRTUAL_KEY]);

impl HeldPaste {
    pub fn press(keys: PasteKeys) -> Option<Self> {
        let (modifiers, key): (&'static [VIRTUAL_KEY], _) = match keys {
            PasteKeys::CtrlV => (&[VK_CONTROL], VK_V),
            PasteKeys::CtrlShiftV => (&[VK_CONTROL, VK_SHIFT], VK_V),
            PasteKeys::ShiftInsert => (&[VK_SHIFT], VK_INSERT),
        };
        let held = Self(modifiers);
        let mut inputs = releases();
        inputs.extend(modifiers.iter().map(|m| key_event(*m, false)));
        inputs.extend([key_event(key, false), key_event(key, true)]);
        // When it fails, dropping `held` makes sure no modifier stays down.
        send(&inputs).then_some(held)
    }
}

impl Drop for HeldPaste {
    fn drop(&mut self) {
        let ups: Vec<INPUT> = self.0.iter().rev().map(|m| key_event(*m, true)).collect();
        send(&ups);
    }
}

pub fn copy() -> bool {
    with_ctrl(VK_C)
}

pub fn undo() -> bool {
    with_ctrl(VK_Z)
}

pub fn enter() -> bool {
    tap(VK_RETURN, 1)
}

pub fn backspace(times: usize) -> bool {
    tap(VK_BACK, times)
}

pub fn type_strokes(strokes: &[Stroke]) -> bool {
    let events: Vec<INPUT> = strokes.iter().flat_map(|s| stroke(*s)).collect();
    send(&releases()) && send_slowly(&events)
}

/// A lone tap of Alt or Win opens a menu. One inert key while it is down prevents that.
pub fn keep_menu_closed() {
    send(&[
        key_event(VIRTUAL_KEY(VK_NOTHING), false),
        key_event(VIRTUAL_KEY(VK_NOTHING), true),
    ]);
}

fn with_ctrl(key: VIRTUAL_KEY) -> bool {
    let mut inputs = releases();
    inputs.extend([
        key_event(VK_CONTROL, false),
        key_event(key, false),
        key_event(key, true),
        key_event(VK_CONTROL, true),
    ]);
    send(&inputs)
}

fn tap(key: VIRTUAL_KEY, times: usize) -> bool {
    let once = [key_event(key, false), key_event(key, true)];
    send(&releases()) && send_slowly(&once.repeat(times))
}

fn stroke(stroke: Stroke) -> Vec<INPUT> {
    let press = |key| vec![key_event(key, false), key_event(key, true)];
    match stroke {
        Stroke::Unit(unit) => vec![unicode_event(unit, false), unicode_event(unit, true)],
        Stroke::Enter => press(VK_RETURN),
        Stroke::Tab => press(VK_TAB),
        Stroke::ShiftEnter => {
            let mut keys = vec![key_event(VK_SHIFT, false)];
            keys.extend(press(VK_RETURN));
            keys.push(key_event(VK_SHIFT, true));
            keys
        }
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: takes a number. The sign bit means "down now".
    unsafe { GetAsyncKeyState(i32::from(key.0)) < 0 }
}

/// Lets go of the modifiers the user still holds, without opening a menu.
fn releases() -> Vec<INPUT> {
    let held: Vec<VIRTUAL_KEY> = MODIFIERS.into_iter().filter(|k| is_down(*k)).collect();
    let mut inputs = Vec::new();
    if held
        .iter()
        .any(|k| [VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN].contains(k))
    {
        let inert = VIRTUAL_KEY(VK_NOTHING);
        inputs.extend([key_event(inert, false), key_event(inert, true)]);
    }
    inputs.extend(held.into_iter().map(|k| key_event(k, true)));
    inputs
}

fn send_slowly(events: &[INPUT]) -> bool {
    events.chunks(TYPE_AT_ONCE * 2).all(|some| {
        let sent = send(some);
        std::thread::sleep(TYPE_PAUSE);
        sent
    })
}

/// All or nothing, with no key of the user in between.
fn send(inputs: &[INPUT]) -> bool {
    if inputs.is_empty() {
        return true;
    }
    // SAFETY: the size given is that of the elements in the slice.
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) as usize == inputs.len() }
}

fn key_event(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = Default::default();
    if [VK_RCONTROL, VK_RMENU, VK_LWIN, VK_RWIN, VK_INSERT].contains(&key) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    // Remote desktops and virtual machines look at the scan code, not at the key.
    // SAFETY: takes numbers.
    let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } as u16;
    input(KEYBDINPUT {
        wVk: key,
        wScan: scan,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: OURS,
    })
}

fn unicode_event(unit: u16, up: bool) -> INPUT {
    let mut flags = KEYEVENTF_UNICODE;
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    let none = VIRTUAL_KEY(0);
    input(KEYBDINPUT {
        wVk: none,
        wScan: unit,
        dwFlags: flags,
        time: 0,
        dwExtraInfo: OURS,
    })
}

fn input(ki: KEYBDINPUT) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki },
    }
}
