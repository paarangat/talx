use crate::{Insert, Inserted};
use std::path::Path;
use talx_core::{AppRef, Permissions, SystemPane};

pub fn frontmost_app() -> Option<AppRef> { todo!() }
pub fn running_apps() -> Vec<AppRef> { todo!() }
pub fn selected_text() -> Option<String> { todo!() }
pub fn insert(_request: &Insert) -> Inserted { todo!() }
pub fn undo_insert() -> bool { todo!() }
pub fn copy(_text: &str) -> bool { todo!() }
pub fn clipboard_text() -> Option<String> { todo!() }
pub fn permissions() -> Permissions { todo!() }
pub fn request_permission(_pane: SystemPane) { todo!() }
pub fn open_pane(_pane: SystemPane) { todo!() }
pub fn mute_others(_mute: bool, _data_dir: &Path) { todo!() }
pub fn system_name() -> String { todo!() }
pub fn computer_name() -> String { todo!() }
pub fn new_paste_permission() -> bool { todo!() }
pub fn has_global_shortcuts() -> bool { todo!() }
pub fn set_launch_at_login(_on: bool, _exe: &Path) -> bool { todo!() }
