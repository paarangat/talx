//! Checks shortcut strings before they are registered.
//!
//! A shortcut is written "Ctrl+Alt+Space": `Cmd` (also the Windows key), `Ctrl`, `Alt` and
//! `Shift`, then one key by its place on the keyboard ("D", "5", "F9", "ArrowUp"). A few keys
//! also work alone, see [`SINGLE_KEYS`].

use crate::Platform::{self, Linux, Macos, Windows};
use crate::ShortcutCheck;

/// Triggers made of one key, which the normal global-shortcut API cannot express.
pub const SINGLE_KEYS: &[&str] =
    &["RightAlt", "RightCmd", "RightCtrl", "RightShift", "Fn", "Mouse3", "Mouse4", "Mouse5"];
const MODIFIERS: &[&str] = &["Cmd", "Ctrl", "Alt", "Shift"];

/// Shortcuts that belong to the system, by what people know them for.
const TAKEN: &[(Platform, &[&str], &str)] = &[
    (Macos, &["Cmd+Space", "Cmd+Alt+Space"], "macOS uses this for Spotlight."),
    (Macos, &["Ctrl+Space", "Ctrl+Alt+Space"], "macOS uses this to switch between keyboard languages."),
    (Macos, &["Cmd+Ctrl+Space"], "macOS uses this for emoji."),
    (Macos, &["Cmd+Tab", "Cmd+Shift+Tab", "Cmd+Backquote"], "macOS uses this to switch between windows."),
    (
        Macos,
        &["Ctrl+ArrowUp", "Ctrl+ArrowDown", "Ctrl+ArrowLeft", "Ctrl+ArrowRight"],
        "macOS uses this for Mission Control.",
    ),
    (Macos, &["Cmd+Shift+3", "Cmd+Shift+4", "Cmd+Shift+5"], "macOS uses this for screenshots."),
    (
        Macos,
        &["Cmd+Ctrl+Q", "Cmd+Shift+Q", "Cmd+Alt+Escape"],
        "macOS uses this to lock, log out or close apps.",
    ),
    (
        Windows,
        &["Alt+Tab", "Alt+Shift+Tab", "Alt+Escape", "Ctrl+Alt+Tab"],
        "Windows uses this to switch between windows.",
    ),
    (Windows, &["Alt+Space"], "Windows uses this for the window menu."),
    (Windows, &["Ctrl+Escape", "Ctrl+Shift+Escape", "Ctrl+Alt+Delete"], "Windows keeps this for itself."),
    (Windows, &["Cmd+Shift+S"], "Windows uses this for screenshots."),
    (
        Windows,
        &["Cmd+Ctrl+D", "Cmd+Ctrl+F4", "Cmd+Ctrl+ArrowLeft", "Cmd+Ctrl+ArrowRight"],
        "Windows uses this for desktops.",
    ),
    (
        Linux,
        &["Alt+Tab", "Alt+Shift+Tab", "Alt+Escape", "Cmd+Tab"],
        "Your desktop uses this to switch between windows.",
    ),
    (Linux, &["Alt+Space"], "Your desktop uses this for the window menu."),
    (
        Linux,
        &["Cmd+Space", "Cmd+Shift+Space"],
        "Your desktop uses this to switch between keyboard languages.",
    ),
    (Linux, &["Cmd+L", "Cmd+D", "Cmd+A", "Cmd+S", "Cmd+V", "Alt+F2"], "Your desktop uses this."),
    (Linux, &["Ctrl+Alt+T"], "Many desktops open the terminal with this."),
    (Linux, &["Ctrl+Alt+Delete", "Ctrl+Alt+Backspace"], "Your desktop uses this to log out."),
    (
        Linux,
        &["Ctrl+Alt+ArrowUp", "Ctrl+Alt+ArrowDown", "Ctrl+Alt+ArrowLeft", "Ctrl+Alt+ArrowRight"],
        "Your desktop uses this for workspaces.",
    ),
];

/// With Cmd on a Mac and Ctrl elsewhere, these work in nearly every app.
const IN_EVERY_APP: &[(&str, &str)] = &[
    ("C", "copying"),
    ("X", "cutting"),
    ("V", "pasting"),
    ("Z", "undoing"),
    ("A", "selecting everything"),
    ("S", "saving"),
    ("F", "searching"),
    ("P", "printing"),
    ("N", "a new window"),
    ("O", "opening files"),
    ("T", "a new tab"),
    ("W", "closing windows"),
    ("Q", "quitting"),
    ("B", "bold text"),
    ("I", "italic text"),
    ("Enter", "sending"),
];

pub fn is_single_key(keys: &str) -> bool {
    SINGLE_KEYS.contains(&keys)
}

/// `others` are the shortcuts already used by Talx: (what it does, keys).
pub fn check(keys: &str, platform: Platform, others: &[(&str, &str)]) -> ShortcutCheck {
    let reason = problem(keys, platform, others);
    ShortcutCheck { ok: reason.is_none(), reason }
}

fn problem(keys: &str, platform: Platform, others: &[(&str, &str)]) -> Option<String> {
    let Some((modifiers, key)) = parts(keys) else {
        return Some("Talx does not know this shortcut. Press the keys again.".into());
    };
    if let Some((what, _)) =
        others.iter().find(|(_, other)| parts(other).is_some_and(|o| o == (modifiers.clone(), key)))
    {
        return Some(format!("Talx already uses this for {what}."));
    }
    if key == "Fn" && platform != Macos {
        return Some("The Fn key only reaches apps on a Mac. Choose another key.".into());
    }
    if is_single_key(key) {
        return None;
    }
    let function_key = key.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
    if modifiers.is_empty() && !function_key && key != "Escape" {
        let helper = if platform == Macos { "Option or Command" } else { "Ctrl or Alt" };
        return Some(format!("You need this key for typing. Hold {helper} with it."));
    }
    if modifiers == ["Shift"] && !function_key {
        return Some("Shift alone is not enough, because you type with it. Add another key.".into());
    }
    if let Some((.., why)) = TAKEN.iter().find(|(p, list, _)| {
        *p == platform && list.iter().any(|k| parts(k) == Some((modifiers.clone(), key)))
    }) {
        return Some(why.to_string());
    }
    if key == "F4" && modifiers == ["Alt"] && platform != Macos {
        return Some("This closes windows. Choose another shortcut.".into());
    }
    if platform == Windows && modifiers == ["Cmd"] {
        return Some("Windows keeps shortcuts with the Windows key for itself. Add Ctrl or Shift.".into());
    }
    let main = if platform == Macos { "Cmd" } else { "Ctrl" };
    let everywhere = IN_EVERY_APP.iter().find(|(k, _)| *k == key).filter(|_| modifiers == [main]);
    everywhere.map(|(_, what)| format!("Other apps use this for {what}."))
}

/// The modifiers in a fixed order and the key. `None` when the text is no shortcut.
fn parts(keys: &str) -> Option<(Vec<&str>, &str)> {
    let mut said: Vec<&str> = keys.split('+').collect();
    let key = said.pop().filter(|k| {
        !k.is_empty() && !MODIFIERS.contains(k) && k.chars().all(|c| c.is_ascii_alphanumeric())
    })?;
    let modifiers: Vec<&str> = MODIFIERS.iter().copied().filter(|m| said.contains(m)).collect();
    let single = is_single_key(key);
    (modifiers.len() == said.len() && (!single || said.is_empty())).then_some((modifiers, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_wrong_in_words() {
        let others = [("dictating", "Alt+Shift+D"), ("cancelling", "Escape")];
        for (platform, keys, wanted) in [
            (Macos, "Cmd+Space", "Spotlight"),
            (Macos, "Alt+Space", ""),
            (Macos, "Cmd+Ctrl+V", ""),
            (Macos, "Cmd+V", "pasting"),
            (Macos, "Fn", ""),
            (Macos, "RightAlt", ""),
            (Macos, "D", "typing. Hold Option"),
            (Windows, "D", "typing. Hold Ctrl"),
            (Windows, "Alt+Space", "window menu"),
            (Windows, "Ctrl+Shift+Space", ""),
            (Windows, "Ctrl+Alt+V", ""),
            (Windows, "Ctrl+C", "copying"),
            (Windows, "Cmd+J", "Windows key"),
            (Windows, "Ctrl+Cmd+J", ""),
            (Windows, "Alt+F4", "closes"),
            (Windows, "Fn", "only reaches"),
            (Windows, "Mouse4", ""),
            (Windows, "F9", ""),
            (Windows, "Shift+F9", ""),
            (Windows, "Shift+K", "Shift alone"),
            (Linux, "Ctrl+Alt+T", "terminal"),
            (Linux, "Ctrl+Alt+Space", ""),
            (Linux, "Shift+Alt+D", "already uses this for dictating"),
            (Linux, "Escape", "already uses this for cancelling"),
            (Linux, "Ctrl+", "does not know"),
            (Linux, "Ctrl", "does not know"),
            (Linux, "Ctrl+Ctrl+D", "does not know"),
            (Linux, "Hyper+D", "does not know"),
            (Linux, "Ctrl+RightAlt", "does not know"),
            (Linux, "", "does not know"),
        ] {
            let check = check(keys, platform, &others);
            let reason = check.reason.unwrap_or_default();
            assert_eq!(check.ok, wanted.is_empty(), "{platform:?} {keys}: {reason}");
            assert!(reason.contains(wanted), "{platform:?} {keys}: {reason}");
        }
    }

    #[test]
    fn the_defaults_work_everywhere() {
        let defaults = crate::Settings::default().shortcuts;
        let here = if cfg!(target_os = "macos") { &[Macos][..] } else { &[Windows, Linux] };
        for platform in here {
            let keys = [&defaults.dictate, &defaults.edit_selection, &defaults.paste_last, &defaults.cancel];
            for (i, k) in keys.iter().enumerate() {
                let others: Vec<(&str, &str)> =
                    keys.iter().enumerate().filter(|(n, _)| *n != i).map(|(_, k)| ("", k.as_str())).collect();
                assert_eq!(check(k, *platform, &others).reason, None, "{platform:?} {k}");
            }
        }
        for keys in ["Alt+Space", "Alt+Shift+Space", "Cmd+Ctrl+V", "Escape"] {
            assert_eq!(check(keys, Macos, &[]).reason, None, "{keys}");
        }
    }
}
