//! Notepad, and somebody typing on a PC.

use std::path::Path;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_A, VK_LCONTROL, VK_RCONTROL,
};

pub const EDITOR: &str = "notepad.exe";

pub type Editor = Child;

pub fn open(file: &Path) -> std::io::Result<Editor> {
    Command::new(EDITOR).arg(file).spawn()
}

pub fn close(mut editor: Editor) {
    let _ = editor.kill();
}

/// Windows needs nothing from the main thread.
pub fn serve(time: Duration) {
    sleep(time);
}

pub fn press(keys: &str) {
    match keys {
        "select-all" => {
            for (key, up) in [(VK_LCONTROL, false), (VK_A, false), (VK_A, true), (VK_LCONTROL, true)] {
                post(key, up);
            }
        }
        "hold-right-ctrl" => {
            post(VK_RCONTROL, false);
            sleep(Duration::from_millis(600));
            post(VK_RCONTROL, true);
        }
        other => panic!("nobody taught this program to press {other}"),
    }
}

fn post(key: VIRTUAL_KEY, up: bool) {
    let mut flags = Default::default();
    if key == VK_RCONTROL {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    // SAFETY: takes numbers.
    let scan = unsafe { MapVirtualKeyW(u32::from(key.0), MAPVK_VK_TO_VSC) } as u16;
    let ki = KEYBDINPUT { wVk: key, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 };
    let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } };
    // SAFETY: the size given is that of the elements in the slice.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    sleep(Duration::from_millis(20));
}
