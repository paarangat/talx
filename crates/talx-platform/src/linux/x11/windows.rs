//! Which app is in front, and which ones are open.

use super::X;
use crate::system::apps;
use talx_core::AppRef;
use x11rb::properties::WmClass;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, Window};

#[derive(Clone, Debug, PartialEq)]
pub struct Active {
    pub window: Window,
    pub app: AppRef,
    pub is_talx: bool,
}

pub enum Front {
    App(Active),
    /// The desktop itself, or an empty workspace. A paste would go nowhere.
    Nothing,
    /// A window that does not say what it is, or a window manager that does not tell.
    Unknown,
}

pub fn frontmost_app() -> Option<AppRef> {
    match front(&X::connect()?) {
        Front::App(active) if !active.is_talx => Some(active.app),
        _ => None,
    }
}

pub fn running_apps() -> Vec<AppRef> {
    let Some(x) = X::connect() else { return Vec::new() };
    let windows = numbers(&x, x.root, x.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW.into());
    let apps =
        windows.into_iter().filter(|window| is_ordinary(&x, *window)).filter_map(|window| app(&x, window));
    apps::tidy(apps.filter(|active| !active.is_talx).map(|active| active.app).collect())
}

pub fn front(x: &X) -> Front {
    if !numbers(x, x.root, x.atoms._NET_SUPPORTED, AtomEnum::ATOM.into())
        .contains(&x.atoms._NET_ACTIVE_WINDOW)
    {
        return with_focus(x).map_or(Front::Unknown, Front::App);
    }
    match numbers(x, x.root, x.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW.into()).first() {
        None | Some(0) => Front::Nothing,
        Some(window) => app(x, *window).map_or(Front::Unknown, Front::App),
    }
}

/// Without help from a window manager: the window with the keyboard, or the one it is inside.
fn with_focus(x: &X) -> Option<Active> {
    let mut window = x.conn.get_input_focus().ok()?.reply().ok()?.focus;
    // 0 and 1 mean "none" and "whatever is under the mouse".
    while window > 1 && window != x.root {
        if let Some(active) = app(x, window) {
            return Some(active);
        }
        window = x.conn.query_tree(window).ok()?.reply().ok()?.parent;
    }
    None
}

fn app(x: &X, window: Window) -> Option<Active> {
    let names = WmClass::get(&x.conn, window).ok()?.reply().ok()??;
    let text = |bytes| String::from_utf8_lossy(bytes).into_owned();
    let (class, instance) = (text(names.class()), text(names.instance()));
    let app = match class.is_empty() {
        true if instance.is_empty() => return None,
        true => apps::app_ref(&instance, None),
        false => apps::app_ref(&class, Some(&instance)),
    };
    let pid = numbers(x, window, x.atoms._NET_WM_PID, AtomEnum::CARDINAL.into());
    Some(Active { window, app, is_talx: pid.first() == Some(&std::process::id()) })
}

/// Panels, docks and the desktop are windows too, but nobody would call them an app.
fn is_ordinary(x: &X, window: Window) -> bool {
    let atoms = |property| numbers(x, window, property, AtomEnum::ATOM.into());
    let kinds = atoms(x.atoms._NET_WM_WINDOW_TYPE);
    !kinds.contains(&x.atoms._NET_WM_WINDOW_TYPE_DOCK)
        && !kinds.contains(&x.atoms._NET_WM_WINDOW_TYPE_DESKTOP)
        && !atoms(x.atoms._NET_WM_STATE).contains(&x.atoms._NET_WM_STATE_SKIP_TASKBAR)
}

fn numbers(x: &X, window: Window, property: Atom, kind: Atom) -> Vec<u32> {
    let reply = x
        .conn
        .get_property(false, window, property, kind, 0, 4096)
        .ok()
        .and_then(|cookie| cookie.reply().ok());
    reply.and_then(|reply| Some(reply.value32()?.collect())).unwrap_or_default()
}
