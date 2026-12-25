//! The pill on Windows. Everything here is in real pixels, because the screens can differ in
//! scale and the position of a window is only exact in the pixels of the screen it is on.

use super::{
    pill,
    place::{Area, Rect},
};
use talx_core::PillAnchor;
use tauri::{AppHandle, WebviewWindow};
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        MONITOR_DEFAULTTONULL,
    },
    System::Console::{AttachConsole, ATTACH_PARENT_PROCESS},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            GetCursorPos, GetForegroundWindow, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos,
            ShowWindow, GWL_EXSTYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW,
        },
    },
};

pub fn prepare() {}

/// An app with windows has no console. This borrows the one `talx --help` was typed into.
pub fn use_parent_console() {
    // SAFETY: takes no pointers, and fails harmlessly when nobody typed anything.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

/// The login item says so itself, with `--hidden`.
pub fn opened_at_login() -> bool {
    false
}

pub fn build_pill(app: &AppHandle) -> tauri::Result<()> {
    pill::dress(pill::Builder::new(app, pill::LABEL, pill::page())).resizable(false).build()?;
    Ok(())
}

/// The screen with the active window, or with the mouse.
pub fn free_area() -> Option<Area> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (0, 0);
    // SAFETY: every pointer is to a variable above that outlives the call.
    unsafe {
        let mut monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONULL);
        if monitor.is_invalid() {
            let mut mouse = POINT::default();
            let _ = GetCursorPos(&mut mouse);
            monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
        }
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same).ok()?;
    }
    let free = info.rcWork;
    let rect = Rect {
        x: free.left.into(),
        y: free.top.into(),
        width: (free.right - free.left).into(),
        height: (free.bottom - free.top).into(),
    };
    Some(Area { rect, scale: f64::from(dpi) / 96.0 * text_scale() })
}

/// The web view also grows with "Text size" in the accessibility settings.
fn text_scale() -> f64 {
    let percent = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Accessibility")
        .and_then(|key| key.get_value::<u32, _>("TextScaleFactor"))
        .unwrap_or(100);
    (f64::from(percent) / 100.0).clamp(1.0, 2.25)
}

pub fn show_pill(window: &WebviewWindow, at: Rect, _: PillAnchor) {
    let Some(hwnd) = handle(window) else {
        return;
    };
    // SAFETY: the window belongs to this thread, and no pointers are passed.
    unsafe {
        // Never takes the keyboard, and is not in Alt+Tab. Said every time, because the window
        // library writes these flags anew when it changes one of its own.
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let wanted = style | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 as isize;
        if style != wanted {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted);
        }
        // Twice: on the way to a screen with another scale, Windows gives the window a size of its
        // own. The second time it is there already.
        for _ in 0..2 {
            let (x, y, width, height) = (at.x as i32, at.y as i32, at.width as i32, at.height as i32);
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            if let Err(e) = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, width, height, flags) {
                log::warn!("the pill is not in its place: {e}");
            }
        }
    }
}

pub fn hide_pill(window: &WebviewWindow) {
    if let Some(hwnd) = handle(window) {
        // SAFETY: takes no pointers.
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

fn handle(window: &WebviewWindow) -> Option<HWND> {
    // Tauri may use another version of the same bindings.
    window.hwnd().ok().map(|h| HWND(h.0))
}
