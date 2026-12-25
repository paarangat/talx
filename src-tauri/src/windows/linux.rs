//! The pill on Linux, and what has to be decided before GTK starts.

use super::{
    layer_shell, pill,
    place::{Area, Rect},
};
use gtk::{
    gdk,
    glib::{
        object::Cast,
        translate::{from_glib_full, ToGlibPtr},
    },
    prelude::*,
};
use std::env::{set_var, var, var_os};
use talx_core::PillAnchor;
use tauri::{AppHandle, LogicalPosition, LogicalSize, WebviewWindow};

/// Runs first, while there is only one thread.
pub fn prepare() {
    // A Wayland app may not say where its window goes. With the layer shell Talx can place the pill
    // anyway. GNOME does not have that, but it runs X11 apps, and those may.
    let wayland = var_os("WAYLAND_DISPLAY").is_some_and(|d| !d.is_empty());
    let gnome = var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_uppercase().contains("GNOME"));
    let x11 = var_os("DISPLAY").is_some_and(|d| !d.is_empty());
    if wayland && x11 && var_os("GDK_BACKEND").is_none() && (gnome || !layer_shell::installed()) {
        gdk::set_allowed_backends("x11");
    }
    choose_renderer();
}

/// WebKit draws an empty window with some graphics drivers, most of all NVIDIA's. Drawing without
/// shared graphics memory works everywhere and is fast enough for a window like ours.
// Adapted from Handy (https://github.com/cjpais/Handy), MIT, Copyright (c) 2025 CJ Pais.
fn choose_renderer() {
    const OLD: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    const NEW: &str = "WEBKIT_DMABUF_RENDERER_FORCE_SHM";
    if var_os(OLD).is_some() || var_os(NEW).is_some() {
        return;
    }
    // SAFETY: these two only read a number that is part of the library.
    let version =
        unsafe { (webkit2gtk_sys::webkit_get_major_version(), webkit2gtk_sys::webkit_get_minor_version()) };
    set_var(if version < (2, 54) { OLD } else { NEW }, "1");
}

pub fn use_parent_console() {}

/// The login item says so itself, with `--hidden`.
pub fn opened_at_login() -> bool {
    false
}

pub fn build_pill(app: &AppHandle) -> tauri::Result<()> {
    let builder = pill::dress(pill::Builder::new(app, pill::LABEL, pill::page()));
    // Not resizable would mean "as large as its content", and nobody can drag it without a frame.
    let window = builder.resizable(true).build()?;
    let window = window.gtk_window()?;
    // Above other windows, never focused, left alone by tiling window managers.
    window.set_type_hint(gdk::WindowTypeHint::Notification);
    window.set_focus_on_map(false);
    layer_shell::adopt(window.upcast_ref());
    Ok(())
}

/// The screen with the active window, or with the mouse. In GTK units, which already are pixels of
/// the page.
pub fn free_area() -> Option<Area> {
    let display = gdk::Display::default()?;
    let monitor =
        active_window(&display).and_then(|window| display.monitor_at_window(&window)).or_else(|| {
            let (_, x, y) = display.default_seat()?.pointer()?.position();
            display.monitor_at_point(x, y)
        });
    // Wayland tells neither. There the desktop picks the screen, and this is only about the size.
    let monitor = monitor.or_else(|| display.monitor(0))?;
    let free = monitor.workarea();
    let rect = Rect {
        x: free.x().into(),
        y: free.y().into(),
        width: free.width().into(),
        height: free.height().into(),
    };
    Some(Area { rect, scale: 1.0 })
}

/// The window with the keyboard, whichever app it belongs to. The bindings leave this one out.
fn active_window(display: &gdk::Display) -> Option<gdk::Window> {
    let screen = display.default_screen();
    // SAFETY: the screen is alive, and the answer is nothing or a window that is ours to release.
    unsafe { from_glib_full(gdk::ffi::gdk_screen_get_active_window(screen.to_glib_none().0)) }
}

pub fn show_pill(window: &WebviewWindow, at: Rect, anchor: PillAnchor) {
    let Ok(gtk_window) = window.gtk_window() else {
        return;
    };
    // `show` alone would leave out the page, which was made while the window was hidden.
    if layer_shell::place(gtk_window.upcast_ref(), at, anchor) {
        gtk_window.show_all();
        return;
    }
    let _ = window.set_size(LogicalSize::new(at.width, at.height));
    let _ = window.set_position(LogicalPosition::new(at.x, at.y));
    if !gtk_window.is_visible() {
        gtk_window.show_all();
        // Some window managers place a new window themselves, whatever was asked before.
        let _ = window.set_position(LogicalPosition::new(at.x, at.y));
    }
}

pub fn hide_pill(window: &WebviewWindow) {
    if let Ok(window) = window.gtk_window() {
        window.hide();
    }
}
