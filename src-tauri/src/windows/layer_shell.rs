//! The layer shell of KDE, Sway, Hyprland and others: a place above all windows that never takes
//! the keyboard. The library is loaded when it is there, so Talx also starts where it is not.

use super::place::{Rect, GAP};
use gtk::{ffi::GtkWindow, glib::translate::ToGlibPtr, prelude::*, Window};
use libloading::{Error, Library};
use std::{ffi::c_int, sync::OnceLock};
use talx_core::PillAnchor;

// From gtk-layer-shell.h.
const LAYER_OVERLAY: c_int = 3;
const KEYBOARD_NONE: c_int = 0;
const LEFT: c_int = 0;
const RIGHT: c_int = 1;
const TOP: c_int = 2;
const BOTTOM: c_int = 3;

type Ask = unsafe extern "C" fn(*mut GtkWindow) -> c_int;
type Set = unsafe extern "C" fn(*mut GtkWindow, c_int);
type SetEdge = unsafe extern "C" fn(*mut GtkWindow, c_int, c_int);

struct LayerShell {
    is_supported: unsafe extern "C" fn() -> c_int,
    init_for_window: unsafe extern "C" fn(*mut GtkWindow),
    is_layer_window: Ask,
    set_layer: Set,
    set_keyboard_mode: Set,
    set_exclusive_zone: Set,
    set_anchor: SetEdge,
    set_margin: SetEdge,
    /// The functions above live in it.
    _library: Library,
}

/// SAFETY: the types above are those in the header of version 0, which this file name stands for.
unsafe fn load() -> Result<LayerShell, Error> {
    let library = Library::new("libgtk-layer-shell.so.0")?;
    Ok(LayerShell {
        is_supported: *library.get(b"gtk_layer_is_supported\0")?,
        init_for_window: *library.get(b"gtk_layer_init_for_window\0")?,
        is_layer_window: *library.get(b"gtk_layer_is_layer_window\0")?,
        set_layer: *library.get(b"gtk_layer_set_layer\0")?,
        set_keyboard_mode: *library.get(b"gtk_layer_set_keyboard_mode\0")?,
        set_exclusive_zone: *library.get(b"gtk_layer_set_exclusive_zone\0")?,
        set_anchor: *library.get(b"gtk_layer_set_anchor\0")?,
        set_margin: *library.get(b"gtk_layer_set_margin\0")?,
        _library: library,
    })
}

fn layer_shell() -> Option<&'static LayerShell> {
    static LOADED: OnceLock<Option<LayerShell>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            // For people whose desktop has trouble with it.
            let unwanted = std::env::var_os("TALX_NO_LAYER_SHELL").is_some();
            // SAFETY: see `load`.
            (!unwanted).then(|| unsafe { load() }.ok()).flatten()
        })
        .as_ref()
}

pub fn installed() -> bool {
    layer_shell().is_some()
}

/// Moves a window that was not shown yet onto the layer, where the desktop has one.
pub fn adopt(window: &Window) {
    let Some(shell) = layer_shell() else {
        return;
    };
    let window: *mut GtkWindow = window.to_glib_none().0;
    // SAFETY: on the main thread, after GTK has started, with a window that is alive.
    unsafe {
        if (shell.is_supported)() == 0 {
            return;
        }
        (shell.init_for_window)(window);
        (shell.set_layer)(window, LAYER_OVERLAY);
        (shell.set_keyboard_mode)(window, KEYBOARD_NONE);
        // Takes no room from others, and stays clear of docks and bars itself.
        (shell.set_exclusive_zone)(window, 0);
    }
}

/// False when the window is not on the layer, so it has to be placed the usual way. The desktop
/// itself picks the screen people are using.
pub fn place(window: &Window, at: Rect, anchor: PillAnchor) -> bool {
    let Some(shell) = layer_shell() else {
        return false;
    };
    let edges = [
        (LEFT, anchor == PillAnchor::BottomLeft),
        (RIGHT, anchor == PillAnchor::BottomRight),
        (TOP, anchor == PillAnchor::Top),
        (BOTTOM, anchor != PillAnchor::Top),
    ];
    let raw: *mut GtkWindow = window.to_glib_none().0;
    // SAFETY: on the main thread, with a window that is alive.
    unsafe {
        if (shell.is_layer_window)(raw) == 0 {
            return false;
        }
        for (edge, on) in edges {
            (shell.set_anchor)(raw, edge, on.into());
            (shell.set_margin)(raw, edge, if on { GAP as c_int } else { 0 });
        }
    }
    window.set_size_request(at.width as i32, at.height as i32);
    // As small as the request allows.
    window.resize(1, 1);
    true
}
