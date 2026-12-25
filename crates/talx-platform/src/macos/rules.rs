//! The decisions of the macOS part that need no Mac, so that they are tested on every system.

use crate::trigger::{Raw, TriggerKey};
use talx_core::types::TypeAccess;

/// `all_apps` is `None` before macOS 27.3, where the permission knows no "only these apps".
pub fn classify(trusted: bool, all_apps: Option<bool>) -> TypeAccess {
    match (trusted, all_apps) {
        (false, _) => TypeAccess::None,
        (true, Some(false)) => TypeAccess::Limited,
        (true, _) => TypeAccess::Full,
    }
}

/// "27.3.1" as (27, 3).
pub fn version(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.trim().split('.').map(|part| part.parse().ok());
    Some((parts.next()??, parts.next().flatten().unwrap_or(0)))
}

/// Since 27.3 the permission to type is given per app or for all apps, and no app can ask for it
/// with a dialog of its own.
pub fn has_app_choice(version: (u32, u32)) -> bool {
    version >= (27, 3)
}

// ───────────────────────────── The text cursor ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Text,
    Password,
    /// Something that cannot take text, like a button or a list of files.
    NotText,
    /// Many apps draw their own text and only report a window or a web page.
    Unknown,
}

pub fn focus(role: &str, subrole: Option<&str>) -> Focus {
    if subrole == Some("AXSecureTextField") {
        return Focus::Password;
    }
    match role {
        "AXTextField" | "AXTextArea" | "AXComboBox" => Focus::Text,
        "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXPopUpButton" | "AXMenuButton" | "AXSlider"
        | "AXImage" | "AXStaticText" | "AXLink" | "AXList" | "AXOutline" | "AXTable" | "AXBrowser"
        | "AXRow" | "AXToolbar" | "AXTabGroup" => Focus::NotText,
        _ => Focus::Unknown,
    }
}

/// Terminals run what they are given, and some use the copy shortcut for something else.
pub fn is_terminal(bundle: &str) -> bool {
    const TERMINALS: [&str; 11] = [
        "com.apple.Terminal",
        "com.googlecode.iterm2",
        "net.kovidgoyal.kitty",
        "org.alacritty",
        "io.alacritty",
        "com.mitchellh.ghostty",
        "com.github.wez.wezterm",
        "dev.warp.Warp-Stable",
        "co.zeit.hyper",
        "org.tabby",
        "com.raphaelamorim.rio",
    ];
    TERMINALS.contains(&bundle)
}

/// Code editors copy the whole line when nothing is selected.
pub fn is_whole_line_copy(bundle: &str, text: &str) -> bool {
    const EDITORS: [&str; 7] = [
        "com.microsoft.VSCode",
        "com.vscodium",
        "com.todesktop.", // Cursor
        "com.exafunction.windsurf",
        "com.jetbrains.",
        "dev.zed.",
        "com.sublimetext.",
    ];
    EDITORS.iter().any(|editor| bundle.starts_with(editor))
        && text.strip_suffix('\n').is_some_and(|line| !line.contains('\n'))
}

// ───────────────────────────── Typing ─────────────────────────────

#[derive(Debug, PartialEq, Eq)]
pub enum Stroke<'a> {
    Text(&'a str),
    NewLine,
}

/// One key event carries at most this many UTF-16 units; macOS cuts off the rest.
const UNITS_PER_EVENT: usize = 20;

/// Splits text into what one key press can carry: a character with everything that belongs to it.
/// Several letters in one press would be quicker, but some apps then take only the first.
pub fn strokes(text: &str) -> Vec<Stroke<'_>> {
    const JOINER: char = '\u{200D}';
    let mut out = Vec::new();
    let mut start = 0;
    let mut previous = None;
    for (at, c) in text.char_indices() {
        let carried = &text[start..at];
        let attached = belongs_to_previous(c) || previous == Some(JOINER);
        let fits = carried.encode_utf16().count() + c.len_utf16() <= UNITS_PER_EVENT;
        previous = Some(c);
        if attached && fits && !carried.is_empty() {
            continue;
        }
        push_text(&mut out, carried);
        start = at;
        if matches!(c, '\n' | '\r') {
            if c == '\n' || !text[at + 1..].starts_with('\n') {
                out.push(Stroke::NewLine);
            }
            start = at + 1;
        }
    }
    push_text(&mut out, &text[start..]);
    out
}

fn push_text<'a>(out: &mut Vec<Stroke<'a>>, text: &'a str) {
    if !text.is_empty() {
        out.push(Stroke::Text(text));
    }
}

/// Accents, emoji variants, skin tones, the joiner of combined emoji and the keycap frame.
fn belongs_to_previous(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{200D}' | '\u{20E3}' | '\u{FE00}'..='\u{FE0F}'
        | '\u{1F3FB}'..='\u{1F3FF}')
}

// ───────────────────────────── Undo ─────────────────────────────

/// How often keys were released and the mouse was pressed since the system started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Activity {
    pub keys: u32,
    pub clicks: u32,
}

/// Whether an undo would still take back what Talx inserted and not something the user did after.
/// Asking for the undo itself takes a shortcut or a click, and so may starting and stopping a
/// dictation in between: that explains two of each.
pub fn undo_hits_insert(then: Activity, now: Activity) -> bool {
    const EXPLAINED: u32 = 2;
    now.keys.wrapping_sub(then.keys) <= EXPLAINED && now.clicks.wrapping_sub(then.clicks) <= EXPLAINED
}

// ───────────────────────────── Triggers ─────────────────────────────

/// What a change of the modifier keys means. `flags` tells left and right apart in its lowest
/// bits, which the documented masks cannot.
pub fn modifier_change(key_code: i64, flags: u64) -> Option<Raw> {
    use TriggerKey::*;
    let (key, bit) = match key_code {
        61 => (Some(RightAlt), 0x40),
        54 => (Some(RightCmd), 0x10),
        62 => (Some(RightCtrl), 0x2000),
        60 => (Some(RightShift), 0x4),
        63 => (Some(Fn), 0x80_0000),
        55 => (None, 0x8),      // left Command
        56 => (None, 0x2),      // left Shift
        58 => (None, 0x20),     // left Option
        59 => (None, 0x1),      // left Control
        57 => (None, 0x1_0000), // Caps Lock
        _ => return None,
    };
    match (key, flags & bit != 0) {
        (Some(key), true) => Some(Raw::Down(key)),
        (Some(key), false) => Some(Raw::Up(key)),
        (None, true) => Some(Raw::Other),
        (None, false) => None,
    }
}

/// 0 and 1 are the left and right button, which never get here.
pub fn mouse_button(number: i64) -> Option<TriggerKey> {
    match number {
        2 => Some(TriggerKey::Mouse3),
        3 => Some(TriggerKey::Mouse4),
        4 => Some(TriggerKey::Mouse5),
        _ => None,
    }
}

// ───────────────────────────── Silence ─────────────────────────────

/// An output device that Talx silenced and has to bring back.
#[derive(Clone, Debug, PartialEq)]
pub struct Silenced {
    pub device: String,
    /// The volume to return to. `None` when the device was muted instead of turned down.
    pub volume: Option<f32>,
}

/// One device per line. The name comes last because it may contain spaces.
pub fn write_silenced(devices: &[Silenced]) -> String {
    let line = |d: &Silenced| match d.volume {
        Some(volume) => format!("{volume} {}\n", d.device),
        None => format!("mute {}\n", d.device),
    };
    devices.iter().map(line).collect()
}

pub fn read_silenced(text: &str) -> Vec<Silenced> {
    let parse = |line: &str| {
        let (how, device) = line.split_once(' ')?;
        let volume = match how {
            "mute" => None,
            volume => Some(volume.parse().ok().filter(|v| (0.0..=1.0).contains(v))?),
        };
        Some(Silenced { device: device.to_owned(), volume })
    };
    text.lines().filter_map(parse).collect()
}

// ───────────────────────────── Start at login ─────────────────────────────

/// Whether this program lives inside an app bundle. macOS only lets those register themselves.
pub fn is_bundled(exe: &str) -> bool {
    exe.contains(".app/Contents/MacOS/")
}

/// An app that was opened right from the download folder runs from a random read-only copy, and
/// that path is gone after the next restart.
pub fn is_temporary_copy(exe: &str) -> bool {
    exe.contains("/AppTranslocation/")
}

pub fn launch_agent(label: &str, exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{label}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{exe}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
</dict>
</plist>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_apps_only_is_not_full_access() {
        assert_eq!(classify(true, Some(false)), TypeAccess::Limited);
        assert_eq!(classify(true, Some(true)), TypeAccess::Full);
        assert_eq!(classify(true, None), TypeAccess::Full);
        assert_eq!(classify(false, Some(true)), TypeAccess::None);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(!has_app_choice(version("26.10").unwrap()));
        assert!(!has_app_choice(version("27").unwrap()));
        assert!(has_app_choice(version("27.3.1\n").unwrap()));
        assert!(has_app_choice(version("27.10").unwrap()));
        assert!(has_app_choice(version("28.0").unwrap()));
        assert_eq!(version("beta"), None);
    }

    #[test]
    fn a_password_field_is_never_a_text_field() {
        assert_eq!(focus("AXTextField", Some("AXSecureTextField")), Focus::Password);
        assert_eq!(focus("AXTextField", Some("AXSearchField")), Focus::Text);
        assert_eq!(focus("AXWebArea", None), Focus::Unknown);
        assert_eq!(focus("AXOutline", None), Focus::NotText);
    }

    #[test]
    fn a_copied_line_without_selection_is_not_a_selection() {
        assert!(is_whole_line_copy("com.microsoft.VSCodeInsiders", "let a = 1;\n"));
        assert!(!is_whole_line_copy("com.microsoft.VSCode", "a\nb\n"));
        assert!(!is_whole_line_copy("com.microsoft.VSCode", "word"));
        assert!(!is_whole_line_copy("com.apple.TextEdit", "a line\n"));
    }

    #[test]
    fn terminals_are_known_by_their_whole_name() {
        assert!(is_terminal("com.apple.Terminal"));
        assert!(is_terminal("com.googlecode.iterm2"));
        assert!(!is_terminal("com.apple.TextEdit"));
        assert!(!is_terminal("com.apple.Terminal.helper"));
    }

    #[test]
    fn an_app_run_from_the_downloads_is_a_temporary_copy() {
        let copy = "/private/var/folders/ab/T/AppTranslocation/1F/d/Talx.app/Contents/MacOS/talx";
        assert!(is_temporary_copy(copy));
        assert!(!is_temporary_copy("/Applications/Talx.app/Contents/MacOS/talx"));
    }

    #[test]
    fn typing_keeps_characters_whole_and_loses_nothing() {
        use Stroke::*;
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let text = format!("e\u{301}{family}\u{1F44D}\u{1F3FD}\r\nß\r\n\nx\r");
        assert_eq!(
            strokes(&text),
            [
                Text("e\u{301}"),
                Text(family),
                Text("\u{1F44D}\u{1F3FD}"),
                NewLine,
                Text("ß"),
                NewLine,
                NewLine,
                Text("x"),
                NewLine,
            ]
        );
        assert_eq!(strokes(""), []);
        assert_eq!(strokes("\u{301}a"), [Text("\u{301}"), Text("a")]);
    }

    #[test]
    fn no_key_press_carries_more_than_macos_accepts() {
        let text = format!("a{}\n", "\u{301}".repeat(50));
        let mut typed = String::new();
        for stroke in strokes(&text) {
            if let Stroke::Text(part) = stroke {
                assert!(part.encode_utf16().count() <= UNITS_PER_EVENT);
                typed.push_str(part);
            }
        }
        assert_eq!(typed, text.trim_end());
    }

    #[test]
    fn undo_stops_once_the_user_went_on_typing() {
        let then = Activity { keys: u32::MAX, clicks: 7 };
        assert!(undo_hits_insert(then, then));
        assert!(undo_hits_insert(then, Activity { keys: 1, clicks: 7 }));
        assert!(!undo_hits_insert(then, Activity { keys: 2, clicks: 7 }));
        assert!(!undo_hits_insert(then, Activity { keys: u32::MAX, clicks: 10 }));
    }

    #[test]
    fn right_and_left_modifiers_are_told_apart() {
        const LEFT_AND_RIGHT_OPTION: u64 = 0x8_0060;
        let right = TriggerKey::RightAlt;
        assert_eq!(modifier_change(61, LEFT_AND_RIGHT_OPTION), Some(Raw::Down(right)));
        // Left Option stays down, so the general Option mask is still set.
        assert_eq!(modifier_change(61, 0x8_0020), Some(Raw::Up(right)));
        assert_eq!(modifier_change(58, LEFT_AND_RIGHT_OPTION), Some(Raw::Other));
        assert_eq!(modifier_change(58, 0x8_0040), None);
        assert_eq!(mouse_button(3), Some(TriggerKey::Mouse4));
        assert_eq!(mouse_button(7), None);
    }

    #[test]
    fn silenced_devices_survive_a_crash() {
        let devices = [
            Silenced { device: "Built In:Output 1".into(), volume: None },
            Silenced { device: "AA-BB:output".into(), volume: Some(0.4375) },
        ];
        assert_eq!(read_silenced(&write_silenced(&devices)), devices);
        // A damaged file must not turn the volume up to something absurd.
        assert_eq!(read_silenced("9.5 speaker\nNaN speaker\n\nmute"), []);
    }

    #[test]
    fn the_login_file_stays_valid_for_odd_paths() {
        let agent = launch_agent("com.talx.app", "/Applications/R&D <x>/talx");
        assert!(agent.contains("<string>/Applications/R&amp;D &lt;x&gt;/talx</string>"));
        assert!(is_bundled("/Applications/Talx.app/Contents/MacOS/talx"));
        assert!(!is_bundled("/Users/a/talx/target/debug/talx"));
    }
}
