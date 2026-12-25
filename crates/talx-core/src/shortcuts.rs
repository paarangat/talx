//! Checks shortcut strings before they are registered.

use crate::{Platform, ShortcutCheck};

/// Triggers made of one key, which the normal global-shortcut API cannot express.
pub const SINGLE_KEYS: &[&str] = &[
    "RightAlt", "RightCmd", "RightCtrl", "RightShift", "Fn", "Mouse3", "Mouse4", "Mouse5",
];

pub fn is_single_key(keys: &str) -> bool {
    SINGLE_KEYS.contains(&keys)
}

/// `others` are the shortcuts already used by Talx: (what it does, keys).
pub fn check(_keys: &str, _platform: Platform, _others: &[(&str, &str)]) -> ShortcutCheck {
    todo!()
}
