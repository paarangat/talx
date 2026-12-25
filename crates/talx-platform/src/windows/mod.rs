//! Windows 10 version 1903 and later, and Windows 11.

mod apps;
mod clipboard;
mod hook;
mod insert;
mod keys;
mod mute;
mod os;
mod rules;
mod selection;
mod settings;
mod uia;
mod window;

pub use apps::{frontmost_app, running_apps};
pub use clipboard::{copy, text as clipboard_text};
pub use hook::start as trigger_source;
pub use insert::{insert, undo_insert};
pub use mute::mute_others;
pub use selection::selected_text;
// There is no question that an app could make Windows ask.
pub use settings::open_pane as request_permission;
pub use settings::{computer_name, open_pane, permissions, set_launch_at_login, system_name};

pub fn new_paste_permission() -> bool {
    false
}

pub fn has_global_shortcuts() -> bool {
    true
}
