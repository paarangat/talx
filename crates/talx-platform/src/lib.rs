//! What differs between macOS, Windows and Linux, behind one small interface.
//!
//! Every function may be called from any thread and none of them panics. Work that the system
//! insists on doing on the main thread goes through [`set_main_thread`].

use std::sync::OnceLock;
use talx_core::{AppRef, PasteMethod, Permissions, ProblemKind, SystemPane};

#[cfg(target_os = "macos")]
#[path = "macos/mod.rs"]
mod system;
#[cfg(windows)]
#[path = "windows/mod.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;

/// The decisions of the Windows version need no Windows, so they are tested everywhere.
#[cfg(all(test, not(windows)))]
#[path = "windows/rules.rs"]
mod windows_rules;

pub mod paste;
pub mod trigger;

type Job = Box<dyn FnOnce() + Send>;
static MAIN: OnceLock<Box<dyn Fn(Job) + Send + Sync>> = OnceLock::new();

/// Tells the crate how to run something on the main thread. Call once at start.
pub fn set_main_thread(run: impl Fn(Job) + Send + Sync + 'static) {
    let _ = MAIN.set(Box::new(run));
}

/// Runs `f` on the main thread and waits, for at most two seconds. Must not be called from the
/// main thread itself.
#[allow(dead_code)]
pub(crate) fn on_main<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    MAIN.get()?(Box::new(move || {
        let _ = tx.send(f());
    }));
    rx.recv_timeout(std::time::Duration::from_secs(2)).ok()
}

/// The app you are working in. `None` on Wayland, or when it is Talx itself.
pub fn frontmost_app() -> Option<AppRef> {
    system::frontmost_app()
}

/// Running apps with windows, for the pickers in Styles and Privacy. Sorted by name.
pub fn running_apps() -> Vec<AppRef> {
    system::running_apps()
}

/// Asks the accessibility interface, then falls back to a copy that puts the clipboard back.
/// Never sends Ctrl+C to a terminal.
pub fn selected_text() -> Option<String> {
    system::selected_text()
}

#[derive(Clone, Debug)]
pub struct Insert {
    pub text: String,
    pub method: PasteMethod,
    pub restore_clipboard: bool,
    pub press_enter: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Inserted {
    Pasted,
    Typed,
    /// The text is on the clipboard. `None` when that is what the user asked for.
    Copied(Option<ProblemKind>),
}

/// Puts text where the cursor is. Blocks until it is done; the text is never lost: whatever
/// goes wrong, it ends on the clipboard.
pub fn insert(request: &Insert) -> Inserted {
    system::insert(request)
}

/// Removes what the previous insert wrote ("scratch that"), if the same app is still in front.
pub fn undo_insert() -> bool {
    system::undo_insert()
}

pub fn copy(text: &str) -> bool {
    system::copy(text)
}

pub fn clipboard_text() -> Option<String> {
    system::clipboard_text()
}

pub fn permissions() -> Permissions {
    system::permissions()
}

/// Shows the system's question where one exists, otherwise opens the right settings page.
pub fn request_permission(pane: SystemPane) {
    system::request_permission(pane)
}

pub fn open_pane(pane: SystemPane) {
    system::open_pane(pane)
}

/// Silences other sound while recording. `mute_others(false)` restores exactly what was there,
/// also after a crash (call it once at start).
pub fn mute_others(mute: bool, data_dir: &std::path::Path) {
    system::mute_others(mute, data_dir)
}

/// "macOS 27.3", "Windows 11", "GNOME on Wayland".
pub fn system_name() -> String {
    system::system_name()
}

pub fn computer_name() -> String {
    system::computer_name()
}

/// macOS 27.3 and later.
pub fn new_paste_permission() -> bool {
    system::new_paste_permission()
}

/// False on Wayland.
pub fn has_global_shortcuts() -> bool {
    system::has_global_shortcuts()
}

pub fn set_launch_at_login(on: bool, exe: &std::path::Path) -> bool {
    system::set_launch_at_login(on, exe)
}
