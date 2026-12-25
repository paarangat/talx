//! Linux is two systems. On X11 everything works by itself. On Wayland the desktop decides, and
//! Talx uses what it finds; see [`wayland`]. This file only chooses between them.

mod apps;
mod autostart;
mod chord;
mod mute;
mod session;
mod settings;
mod tools;
mod undo;
mod wayland;
mod x11;

pub use autostart::set_launch_at_login;
pub use mute::mute_others;

use crate::{Insert, Inserted};
use session::Session;
use std::sync::OnceLock;
use talx_core::{AppRef, MicAccess, Permissions, SystemPane, TypeAccess};

pub fn frontmost_app() -> Option<AppRef> {
    let session = Session::current();
    if session.wayland {
        wayland::frontmost_app(session)
    } else {
        x11::frontmost_app()
    }
}

pub fn running_apps() -> Vec<AppRef> {
    let session = Session::current();
    if session.wayland {
        wayland::running_apps(session)
    } else {
        x11::running_apps()
    }
}

pub fn selected_text() -> Option<String> {
    if Session::current().wayland {
        wayland::selected_text()
    } else {
        x11::selected_text()
    }
}

pub fn insert(request: &Insert) -> Inserted {
    let session = Session::current();
    if session.wayland {
        wayland::insert(session, request)
    } else {
        x11::insert(request)
    }
}

pub fn undo_insert() -> bool {
    let session = Session::current();
    if session.wayland {
        wayland::undo_insert(session)
    } else {
        x11::undo_insert()
    }
}

pub fn copy(text: &str) -> bool {
    if Session::current().wayland {
        wayland::copy(text)
    } else {
        x11::copy(text)
    }
}

pub fn clipboard_text() -> Option<String> {
    if Session::current().wayland {
        wayland::clipboard_text()
    } else {
        x11::clipboard_text()
    }
}

/// Asked again and again while the settings are open, so it has to be quick.
pub fn permissions() -> Permissions {
    let session = Session::current();
    let (can_type, can_listen) =
        if session.wayland { (wayland::can_type(session), false) } else { x11_abilities() };
    Permissions {
        // Linux has no such permission. If the microphone is off, recording says so.
        microphone: MicAccess::Granted,
        typing: if can_type { TypeAccess::Full } else { TypeAccess::None },
        key_listening: can_listen,
    }
}

/// Typing and listening. Fixed for as long as the X server runs.
fn x11_abilities() -> (bool, bool) {
    static ABILITIES: OnceLock<(bool, bool)> = OnceLock::new();
    *ABILITIES.get_or_init(|| (x11::can_type(), x11::can_listen()))
}

/// There is nothing to ask on Linux.
pub fn request_permission(pane: SystemPane) {
    open_pane(pane);
}

pub fn open_pane(pane: SystemPane) {
    settings::open_pane(Session::current(), pane);
}

pub fn system_name() -> String {
    Session::current().title()
}

/// The name its owner gave the computer, or else its name in the network.
pub fn computer_name() -> String {
    let read = |file: &str| std::fs::read_to_string(file).unwrap_or_default();
    let info = read("/etc/machine-info");
    let pretty = info.lines().find_map(|line| line.strip_prefix("PRETTY_HOSTNAME="));
    let names = [
        pretty.unwrap_or_default().trim_matches(['"', '\'']).to_string(),
        read("/etc/hostname"),
        read("/proc/sys/kernel/hostname"),
    ];
    let name = names.iter().map(|name| name.trim()).find(|name| !name.is_empty());
    name.unwrap_or("Linux").to_string()
}

pub fn new_paste_permission() -> bool {
    false
}

/// Wayland desktops keep shortcuts to themselves. There the user adds one for `talx toggle` in
/// the settings of the desktop.
pub fn has_global_shortcuts() -> bool {
    let session = Session::current();
    session.x11 && !session.wayland
}

pub fn trigger_source(sink: crate::trigger::Sink) -> Option<crate::trigger::Handle> {
    has_global_shortcuts().then(|| x11::listen(sink)).flatten()
}
