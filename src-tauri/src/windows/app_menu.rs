//! The menu at the top of the screen on macOS. It is our own only because the ready-made "Quit"
//! would end Talx in the middle of a sentence.

use crate::tray::{QUIT, SETTINGS};
use tauri::{
    menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem as Ready, Submenu},
    AppHandle, Wry,
};

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let about = AboutMetadata { version: Some(env!("CARGO_PKG_VERSION").into()), ..Default::default() };
    let talx = Submenu::with_items(
        app,
        "Talx",
        true,
        &[
            &Ready::about(app, Some("About Talx"), Some(about))?,
            &Ready::separator(app)?,
            &MenuItem::with_id(app, SETTINGS, "Settings…", true, Some("Cmd+,"))?,
            &Ready::separator(app)?,
            &Ready::hide(app, Some("Hide Talx"))?,
            &Ready::hide_others(app, None)?,
            &Ready::show_all(app, None)?,
            &Ready::separator(app)?,
            &MenuItem::with_id(app, QUIT, "Quit Talx", true, Some("Cmd+Q"))?,
        ],
    )?;
    // Without these, copy and paste do not work in a web view.
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &Ready::undo(app, None)?,
            &Ready::redo(app, None)?,
            &Ready::separator(app)?,
            &Ready::cut(app, None)?,
            &Ready::copy(app, None)?,
            &Ready::paste(app, None)?,
            &Ready::select_all(app, None)?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &Ready::minimize(app, None)?,
            &Ready::maximize(app, None)?,
            &Ready::fullscreen(app, None)?,
            &Ready::separator(app)?,
            &Ready::close_window(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&talx, &edit, &window])
}
