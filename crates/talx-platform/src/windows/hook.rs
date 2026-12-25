//! Watches single keys and mouse buttons, for triggers that Windows' own shortcuts cannot do.
//!
//! Windows calls the hooks for every key and holds that key back until they return, so they do
//! next to nothing. They never swallow a key, and they exist only while a trigger needs them.

use super::keys::{self, OURS};
use super::rules;
use crate::trigger::{Handle, Raw, Sink, Source, TriggerKey};
use parking_lot::Mutex;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::mpsc::sync_channel;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, EVENT_SYSTEM_DESKTOPSWITCH, GetMessageW, HC_ACTION, HHOOK,
    HOOKPROC, KBDLLHOOKSTRUCT, KillTimer, LLKHF_UP, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
    WH_MOUSE_LL, WINDOWS_HOOK_ID, WINEVENT_OUTOFCONTEXT, WM_APP, WM_MBUTTONDOWN, WM_MBUTTONUP,
    WM_QUIT, WM_TIMER, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

/// The keys to watch have changed, or the hooks have to be made anew.
const RENEW: u32 = WM_APP;
const KEEP_MENU_CLOSED: u32 = WM_APP + 1;
/// The lock screen and the "Do you want to allow this app" question get a desktop of their own. We
/// do not see keys that are let go there.
const DESKTOP_CHANGED: u32 = WM_APP + 2;

/// Windows removes a hook that once answered late, for example while the computer woke up, and
/// tells nobody. So we make them anew every now and then.
const RENEW_EVERY_MS: u32 = 30_000;

pub fn start(sink: Sink) -> Option<Handle> {
    let wanted = Arc::new(Mutex::new(Vec::new()));
    let keys = wanted.clone();
    let (ready, thread) = sync_channel(1);
    std::thread::Builder::new()
        .name("talx-keys".into())
        .spawn(move || {
            let mut message = MSG::default();
            // SAFETY: looking for messages gives the thread a queue, so that nothing sent to it
            // from here on is lost.
            let id = unsafe {
                let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
                GetCurrentThreadId()
            };
            SINK.set(Some(sink));
            if ready.send(id).is_ok() {
                run(&keys);
            }
        })
        .ok()?;
    Some(Box::new(Watcher {
        thread: thread.recv().ok()?,
        wanted,
    }))
}

struct Watcher {
    thread: u32,
    wanted: Arc<Mutex<Vec<TriggerKey>>>,
}

impl Source for Watcher {
    fn watch(&self, keys: &[TriggerKey]) {
        *self.wanted.lock() = keys.to_vec();
        post(self.thread, RENEW);
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        post(self.thread, WM_QUIT);
    }
}

fn post(thread: u32, message: u32) {
    // SAFETY: takes numbers; a thread that is gone makes it fail.
    let _ = unsafe { PostThreadMessageW(thread, message, WPARAM(0), LPARAM(0)) };
}

// Windows calls the hooks on the thread that made them, so they need no locks.
thread_local! {
    static SINK: RefCell<Option<Sink>> = const { RefCell::new(None) };
    static WATCHED: RefCell<Vec<TriggerKey>> = const { RefCell::new(Vec::new()) };
    static HELD: RefCell<Vec<TriggerKey>> = const { RefCell::new(Vec::new()) };
}

fn run(wanted: &Mutex<Vec<TriggerKey>>) {
    let mut message = MSG::default();
    // SAFETY: the callback is a plain function; both are undone below. A busy computer must not
    // make the hooks slow, hence the priority.
    let (desktop, timer) = unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let event = EVENT_SYSTEM_DESKTOPSWITCH;
        let desktop = SetWinEventHook(
            event,
            event,
            None,
            Some(on_desktop_change),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        (desktop, SetTimer(None, 0, RENEW_EVERY_MS, None))
    };
    let mut hooks = Hooks::default();
    // SAFETY: `message` outlives the calls. The answer is negative when something is wrong.
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
        match message.message {
            RENEW => hooks.renew(&wanted.lock()),
            WM_TIMER if HELD.with_borrow(Vec::is_empty) => hooks.renew(&wanted.lock()),
            WM_TIMER => {}
            KEEP_MENU_CLOSED => keys::keep_menu_closed(),
            DESKTOP_CHANGED => {
                HELD.with_borrow_mut(Vec::clear);
                send(Raw::Lost);
                hooks.renew(&wanted.lock());
            }
            // SAFETY: passes on what Windows gave us.
            _ => unsafe {
                DispatchMessageW(&message);
            },
        }
    }
    // SAFETY: made above, by this thread.
    unsafe {
        let _ = UnhookWinEvent(desktop);
        let _ = KillTimer(None, timer);
    }
}

#[derive(Default)]
struct Hooks {
    keyboard: Option<HHOOK>,
    mouse: Option<HHOOK>,
}

impl Hooks {
    fn renew(&mut self, wanted: &[TriggerKey]) {
        self.remove();
        WATCHED.set(wanted.to_vec());
        HELD.with_borrow_mut(|held| held.retain(|k| wanted.contains(k)));
        // For a mouse trigger, the keyboard has nothing to say: typing does not cancel it.
        if wanted.iter().any(|k| !k.is_mouse()) {
            self.keyboard = hook(WH_KEYBOARD_LL, Some(on_key));
        }
        if wanted.iter().any(|k| k.is_mouse()) {
            self.mouse = hook(WH_MOUSE_LL, Some(on_mouse));
        }
    }

    fn remove(&mut self) {
        for hook in [self.keyboard.take(), self.mouse.take()]
            .into_iter()
            .flatten()
        {
            // SAFETY: made by `hook` and removed once. Fails when Windows has removed it already.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.remove();
    }
}

fn hook(what: WINDOWS_HOOK_ID, callback: HOOKPROC) -> Option<HHOOK> {
    // SAFETY: the callback is a plain function in this program, which stays loaded.
    let made = unsafe {
        let program = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
        SetWindowsHookExW(what, callback, program, 0)
    };
    made.inspect_err(|e| log::warn!("Windows refused to watch the trigger key: {e}"))
        .ok()
}

unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for this code, Windows passes a pointer that is valid during the call.
        let key = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if key.dwExtraInfo != OURS {
            let down = key.flags.0 & LLKHF_UP.0 == 0;
            if let Some(raw) = rules::read_key(key.vkCode, key.scanCode, down) {
                report(raw);
            }
        }
    }
    // SAFETY: passes on what Windows gave us.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn on_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam.0 as u32;
    let is_button = matches!(
        message,
        WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP
    );
    // Moves come by the hundred per second and go straight through.
    if code == HC_ACTION as i32 && is_button {
        // SAFETY: for this code, Windows passes a pointer that is valid during the call.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let key = match (message, event.mouseData >> 16) {
            (WM_MBUTTONDOWN | WM_MBUTTONUP, _) => TriggerKey::Mouse3,
            (_, 1) => TriggerKey::Mouse4,
            _ => TriggerKey::Mouse5,
        };
        let down = matches!(message, WM_MBUTTONDOWN | WM_XBUTTONDOWN);
        report(if down { Raw::Down(key) } else { Raw::Up(key) });
    }
    // SAFETY: passes on what Windows gave us.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn on_desktop_change(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // SAFETY: takes nothing.
    post(unsafe { GetCurrentThreadId() }, DESKTOP_CHANGED);
}

/// Passes on the watched keys, and only while one of them is down that some other key was pressed.
/// What people type is nobody's business.
fn report(raw: Raw) {
    let is_watched = |key| WATCHED.with_borrow(|w| w.contains(&key));
    let raw = match raw {
        Raw::Down(key) if !is_watched(key) => Raw::Other,
        Raw::Up(key) if !is_watched(key) => return,
        raw => raw,
    };
    let was_held = HELD.with_borrow(|held| !held.is_empty());
    match raw {
        Raw::Other if !was_held => return,
        Raw::Down(key) => {
            let is_new = HELD.with_borrow_mut(|held| {
                let is_new = !held.contains(&key);
                if is_new {
                    held.push(key);
                }
                is_new
            });
            if is_new && matches!(key, TriggerKey::RightAlt | TriggerKey::RightCmd) {
                // Not from here: pressing a key inside the hook would keep this one waiting.
                // SAFETY: takes nothing.
                post(unsafe { GetCurrentThreadId() }, KEEP_MENU_CLOSED);
            }
        }
        Raw::Up(key) => HELD.with_borrow_mut(|held| held.retain(|k| *k != key)),
        Raw::Other | Raw::Lost => {}
    }
    send(raw);
}

fn send(raw: Raw) {
    SINK.with_borrow(|sink| {
        if let Some(sink) = sink {
            sink.send(raw);
        }
    });
}
