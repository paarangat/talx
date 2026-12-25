//! macOS, from version 13 on.
//!
//! The rules that make a difference: everything about the clipboard happens on the main thread
//! and every wait happens off it, because apps collect pasted text through the main thread.
//! Every question to another app has a time limit.

mod access;
mod apps;
mod ax;
mod insert;
mod keys;
mod login;
mod machine;
mod main_thread;
mod mute;
mod pasteboard;
mod permissions;
mod rules;
mod selection;

mod trigger;

pub use apps::{frontmost_app, running_apps};
pub use insert::{insert, undo_insert};
pub use login::set_launch_at_login;
pub use machine::{computer_name, new_paste_permission, system_name};
pub use mute::mute_others;
pub use pasteboard::{copy, text as clipboard_text};
pub use permissions::{open_pane, permissions, request_permission};
pub use selection::selected_text;
pub(crate) use trigger::trigger_source;

pub fn has_global_shortcuts() -> bool {
    true
}
