//! The two windows: the main window, which opens and closes, and the pill, which floats.

#[cfg(target_os = "macos")]
mod app_menu;
#[cfg(target_os = "linux")]
mod layer_shell;
mod main_window;
mod pill;
mod place;

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "windows", path = "win.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod desktop;

#[cfg(target_os = "macos")]
pub use app_menu::build as app_menu;
pub use desktop::{opened_at_login, prepare, use_parent_console};
pub use main_window::{hide as hide_main, show as show_main};
pub use pill::{session_changed, size as pill_size, LABEL as PILL};

use talx_core::Settings;
use tauri::{AppHandle, Manager, Window, WindowEvent};

/// Makes both windows, hidden. The main window loads now so that it opens at once later.
pub fn create(app: &AppHandle, settings: &Settings) -> tauri::Result<()> {
    main_window::create(app, settings.appearance.theme)?;
    pill::create(app, settings);
    Ok(())
}

pub fn settings_changed(app: &AppHandle, settings: &Settings) {
    main_window::dress(app, settings.appearance.theme);
    pill::settings_changed(app, settings);
}

pub fn event(window: &Window, event: &WindowEvent) {
    match (window.label(), event) {
        (main_window::LABEL, WindowEvent::CloseRequested { api, .. }) => {
            api.prevent_close();
            hide_main(window.app_handle());
        }
        (main_window::LABEL, WindowEvent::ThemeChanged(theme)) => {
            main_window::paint(window.app_handle(), *theme)
        }
        // People come back here from the system settings, where they may just have allowed Talx to
        // type or to notice keys.
        (main_window::LABEL, WindowEvent::Focused(true)) => {
            let app = window.app_handle().clone();
            crate::hotkeys::refresh(&app);
            std::thread::spawn(move || crate::commands::look_at_permissions(&app));
        }
        (PILL, WindowEvent::ScaleFactorChanged { .. }) => pill::settle(window.app_handle()),
        _ => {}
    }
}
