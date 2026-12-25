//! The hidden window that owns the clipboard during a paste. Windows asks it for the text at the
//! moment an app pastes, which is how we know that the paste has arrived.

use super::{apps, clipboard};
use std::cell::{Cell, RefCell};
use std::sync::Once;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::GetOpenClipboardWindow;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MsgWaitForMultipleObjectsEx,
    PeekMessageW, RegisterClassW, HWND_MESSAGE, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_DESTROYCLIPBOARD, WM_RENDERALLFORMATS, WM_RENDERFORMAT, WNDCLASSW,
};

const CLASS: PCWSTR = w!("TalxClipboard");

/// Somebody has collected the text.
#[derive(Clone, Copy)]
pub struct Read {
    pub at: Instant,
    /// The process, when it says who it is.
    pub by: Option<u32>,
}

// A window belongs to the thread that made it, and so does all this.
thread_local! {
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static READ: Cell<Option<Read>> = const { Cell::new(None) };
    static REPLACED: Cell<bool> = const { Cell::new(false) };
}

pub struct ClipboardWindow(HWND);

impl ClipboardWindow {
    /// One per thread.
    pub fn open(text: &str) -> Option<Self> {
        static REGISTERED: Once = Once::new();
        TEXT.replace(clipboard::text_bytes(text));
        READ.set(None);
        REPLACED.set(false);
        // SAFETY: the class name is a literal and `on_message` lives as long as the program.
        unsafe {
            let program = HINSTANCE(GetModuleHandleW(None).ok()?.0);
            REGISTERED.call_once(|| {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(on_message),
                    hInstance: program,
                    lpszClassName: CLASS,
                    ..Default::default()
                };
                RegisterClassW(&class);
            });
            let (plain, normal) = (WINDOW_EX_STYLE(0), WINDOW_STYLE(0));
            let (parent, program) = (Some(HWND_MESSAGE), Some(program));
            CreateWindowExW(plain, CLASS, None, normal, 0, 0, 0, 0, parent, None, program, None)
                .ok()
                .map(Self)
        }
    }

    pub fn handle(&self) -> HWND {
        self.0
    }

    /// Answers whoever asks for the text, for at most this long. Returns early after an answer.
    pub fn serve(&self, max: Duration) {
        // A little over rather than under, or the caller would ask again for the last fraction.
        let wait = u32::try_from(max.as_millis()).unwrap_or(u32::MAX - 1) + u32::from(!max.is_zero());
        let mut message = MSG::default();
        // SAFETY: `message` outlives the calls. Requests from other programs are answered inside
        // `PeekMessageW`.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
        }
    }

    /// Windows asks once and hands out copies after that, so there is one of these per paste.
    pub fn take_read(&self) -> Option<Read> {
        READ.take()
    }

    /// Something else is on the clipboard by now.
    pub fn was_replaced(&self) -> bool {
        REPLACED.get()
    }
}

impl Drop for ClipboardWindow {
    fn drop(&mut self) {
        // SAFETY: made by this thread; the type is not `Send`.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_RENDERFORMAT if wparam.0 == clipboard::UNICODE_TEXT as usize => {
            // SAFETY: takes nothing.
            let reader = unsafe { GetOpenClipboardWindow() }.ok();
            TEXT.with_borrow(|text| clipboard::put(clipboard::UNICODE_TEXT, text));
            READ.set(Some(Read { at: Instant::now(), by: reader.and_then(apps::window_process) }));
        }
        // Comes when the window closes, also when the clipboard has its old content back by then.
        WM_RENDERALLFORMATS if !REPLACED.get() => {
            TEXT.with_borrow(|text| clipboard::hand_over_for_good(window, text));
        }
        WM_DESTROYCLIPBOARD => REPLACED.set(true),
        // SAFETY: passes on what Windows gave us.
        _ => return unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
    LRESULT(0)
}
