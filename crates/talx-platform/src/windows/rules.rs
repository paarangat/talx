//! Decisions that need no Windows to be checked. This file is also compiled for tests on other
//! systems, so nothing in here may call Windows.

use crate::trigger::{Raw, TriggerKey};
use talx_core::MicAccess;

// ───────────────────────────── Apps ─────────────────────────────

/// The keys that paste. Terminals disagree about this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteKeys {
    CtrlV,
    CtrlShiftV,
    ShiftInsert,
}

/// Places where Ctrl+C stops the running program and Ctrl+Z suspends it. Emacs is here because
/// Ctrl+C and Ctrl+V mean something else entirely there.
const TERMINALS: &[(&str, PasteKeys)] = &[
    ("alacritty.exe", PasteKeys::CtrlShiftV),
    ("bash.exe", PasteKeys::CtrlV),
    ("cmd.exe", PasteKeys::CtrlV),
    ("conemu.exe", PasteKeys::ShiftInsert),
    ("conemu64.exe", PasteKeys::ShiftInsert),
    ("conhost.exe", PasteKeys::CtrlV),
    ("contour.exe", PasteKeys::CtrlShiftV),
    ("emacs.exe", PasteKeys::ShiftInsert),
    ("hyper.exe", PasteKeys::CtrlShiftV),
    ("kitty.exe", PasteKeys::ShiftInsert),
    ("mintty.exe", PasteKeys::ShiftInsert),
    ("mobaxterm.exe", PasteKeys::ShiftInsert),
    ("openconsole.exe", PasteKeys::CtrlV),
    ("powershell.exe", PasteKeys::CtrlV),
    ("putty.exe", PasteKeys::ShiftInsert),
    ("pwsh.exe", PasteKeys::CtrlV),
    ("rio.exe", PasteKeys::CtrlShiftV),
    ("securecrt.exe", PasteKeys::ShiftInsert),
    ("tabby.exe", PasteKeys::CtrlShiftV),
    ("warp.exe", PasteKeys::CtrlShiftV),
    ("wezterm-gui.exe", PasteKeys::CtrlShiftV),
    ("windowsterminal.exe", PasteKeys::CtrlV),
    ("wsl.exe", PasteKeys::CtrlV),
    ("xshell.exe", PasteKeys::ShiftInsert),
];

/// A console window belongs to the program running in it (python.exe, node.exe), so the window
/// class says more than the exe name.
const TERMINAL_CLASSES: &[&str] = &[
    "ConsoleWindowClass",
    "PseudoConsoleWindow",
    "CASCADIA_HOSTING_WINDOW_CLASS",
];

pub fn paste_keys(exe: &str) -> PasteKeys {
    let found = TERMINALS.iter().find(|(name, _)| *name == exe);
    found.map_or(PasteKeys::CtrlV, |(_, keys)| *keys)
}

pub fn is_terminal(exe: &str, class: &str) -> bool {
    TERMINAL_CLASSES.contains(&class) || TERMINALS.iter().any(|(name, _)| *name == exe)
}

/// Chat apps send the message on Enter, so a new line has to be Shift+Enter.
pub fn enter_sends(exe: &str) -> bool {
    const CHATS: &[&str] = &[
        "discord.exe",
        "ms-teams.exe",
        "signal.exe",
        "slack.exe",
        "teams.exe",
        "telegram.exe",
        "whatsapp.exe",
        "whatsapp.root.exe",
    ];
    CHATS.contains(&exe)
}

/// Editors copy the whole line when nothing is selected. That is not a selection.
pub fn is_whole_line_copy(exe: &str, text: &str) -> bool {
    const EDITORS: &[&str] = &[
        "clion64.exe",
        "code - insiders.exe",
        "code.exe",
        "cursor.exe",
        "datagrip64.exe",
        "devenv.exe",
        "goland64.exe",
        "idea64.exe",
        "notepad++.exe",
        "phpstorm64.exe",
        "pycharm64.exe",
        "rider64.exe",
        "rubymine64.exe",
        "rustrover64.exe",
        "studio64.exe",
        "sublime_text.exe",
        "vscodium.exe",
        "webstorm64.exe",
        "windsurf.exe",
        "zed.exe",
    ];
    EDITORS.contains(&exe)
        && text
            .strip_suffix('\n')
            .is_some_and(|line| !line.contains('\n'))
}

/// Windows that belong to Windows itself and are not apps anybody writes in.
pub fn is_shell_part(exe: &str, class: &str) -> bool {
    const PARTS: &[&str] = &[
        "applicationframehost.exe",
        "lockapp.exe",
        "searchapp.exe",
        "searchhost.exe",
        "shellexperiencehost.exe",
        "shellhost.exe",
        "startmenuexperiencehost.exe",
        "systemsettingsbroker.exe",
        "textinputhost.exe",
    ];
    // Explorer is also the desktop and the taskbar. Only its folder windows are an app.
    PARTS.contains(&exe) || (exe == "explorer.exe" && class != "CabinetWClass")
}

/// "Google Chrome" from what the exe file says about itself, or something readable made from its
/// name when it says nothing useful.
pub fn friendly_name(description: &str, product: &str, exe: &str) -> String {
    for said in [description, product] {
        // "Notepad++ : a free (GNU) source code editor"
        let said = said
            .split(" : ")
            .next()
            .unwrap_or(said)
            .trim_matches(['\0', ' ']);
        let said = said.strip_suffix(".exe").unwrap_or(said);
        match said {
            "" | "Electron" => {}
            "Windows Explorer" => return "File Explorer".into(),
            _ => return said.into(),
        }
    }
    let stem = exe.strip_suffix(".exe").unwrap_or(exe);
    let mut letters = stem.chars();
    letters
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
}

// ───────────────────────────── Text ─────────────────────────────

/// Windows apps expect \r\n on the clipboard; older ones show a lone \n as nothing.
pub fn to_clipboard(text: &str) -> String {
    from_app(text).replace('\n', "\r\n")
}

/// Word separates paragraphs with \r, most others with \r\n.
pub fn from_app(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// One UTF-16 unit. Emoji need two in a row.
    Unit(u16),
    Enter,
    ShiftEnter,
    Tab,
}

pub fn strokes(text: &str, enter_sends: bool) -> Vec<Stroke> {
    let mut out = Vec::with_capacity(text.len());
    for c in from_app(text).chars() {
        match c {
            '\n' if enter_sends => out.push(Stroke::ShiftEnter),
            '\n' => out.push(Stroke::Enter),
            '\t' => out.push(Stroke::Tab),
            _ => out.extend(c.encode_utf16(&mut [0; 2]).iter().map(|u| Stroke::Unit(*u))),
        }
    }
    out
}

/// How often to press Backspace to remove `text`. Accents, joiners and skin tones go together with
/// the character before them.
pub fn backspaces(text: &str) -> usize {
    let attached = |c: char| {
        matches!(c, '\u{300}'..='\u{36f}' | '\u{20e3}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{1f3fb}'..='\u{1f3ff}')
    };
    let mut joined = false;
    let mut count = 0;
    for c in from_app(text).chars() {
        if c == '\u{200d}' {
            joined = true;
        } else {
            count += usize::from(!joined && !attached(c));
            joined = false;
        }
    }
    count
}

// ───────────────────────────── Clipboard ─────────────────────────────

/// Whether a clipboard format can be kept as plain bytes and put back later.
///
/// Left out: what Windows makes again by itself (old text formats from the Unicode text, drawing
/// objects from the bitmap bytes), and what OLE and Outlook use to call back into an app that no longer owns the clipboard. Without those,
/// the pasting app falls back to the plain formats, which we do keep.
pub fn can_keep_format(id: u32, name: &str) -> bool {
    const ANSI_TEXT: u32 = 1;
    const BITMAP: u32 = 2;
    const OEM_TEXT: u32 = 7;
    const METAFILE: u32 = 3;
    const PALETTE: u32 = 9;
    const ENHANCED_METAFILE: u32 = 14;
    let by_id = ![ANSI_TEXT, BITMAP, METAFILE, OEM_TEXT, PALETTE, ENHANCED_METAFILE].contains(&id)
        // Owner-drawn, "display" copies, private handles and drawing objects.
        && !(0x80..=0x8f).contains(&id)
        && !(0x200..=0x3ff).contains(&id);
    let by_name = !matches!(
        name,
        "DataObject"
            | "Ole Private Data"
            | "FileContents"
            | "FileGroupDescriptor"
            | "FileGroupDescriptorW"
    );
    by_id && by_name
}

// ───────────────────────────── Keys ─────────────────────────────

/// On layouts with AltGr, Windows makes up a left Ctrl before every right Alt. Real Ctrl keys
/// never have this scan code.
const ALTGR_CTRL_SCAN: u32 = 0x21d;
const VK_LCONTROL: u32 = 0xa2;
/// Assigned to no key. Pressed by us, AutoHotkey and others to keep Alt from opening a menu.
pub const VK_NOTHING: u16 = 0xe8;

pub fn is_altgr_ctrl(vk: u32, scan: u32) -> bool {
    vk == VK_LCONTROL && scan == ALTGR_CTRL_SCAN
}

/// What a keyboard event means for triggers; `None` when it means nothing.
pub fn read_key(vk: u32, scan: u32, down: bool) -> Option<Raw> {
    if is_altgr_ctrl(vk, scan) || vk == u32::from(VK_NOTHING) {
        return None;
    }
    let key = match vk {
        0xa5 => TriggerKey::RightAlt,
        0x5c => TriggerKey::RightCmd,
        0xa3 => TriggerKey::RightCtrl,
        0xa1 => TriggerKey::RightShift,
        _ => return down.then_some(Raw::Other),
    };
    Some(if down { Raw::Down(key) } else { Raw::Up(key) })
}

// ───────────────────────────── System ─────────────────────────────

/// `answers` are the switches in Settings > Privacy > Microphone, from the whole computer down to
/// "Let desktop apps access your microphone". A missing one is on.
pub fn microphone(answers: &[Option<String>]) -> MicAccess {
    let off = answers
        .iter()
        .flatten()
        .any(|a| a.eq_ignore_ascii_case("deny"));
    if off {
        MicAccess::Denied
    } else {
        MicAccess::Granted
    }
}

/// Windows 11 still calls itself "Windows 10" in the registry; only the build number tells.
pub fn windows_name(product: &str, build: u32) -> String {
    match product.find("Server") {
        Some(_) => product.trim().into(),
        None if build >= 22_000 => "Windows 11".into(),
        None => "Windows 10".into(),
    }
}

/// Task Manager keeps its own switch for every start-up app: an odd first byte means off.
pub fn is_startup_disabled(approved: &[u8]) -> bool {
    approved.first().is_some_and(|b| b & 1 == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminals_are_known_by_name_or_by_window() {
        assert!(is_terminal("windowsterminal.exe", ""));
        assert!(is_terminal("python.exe", "ConsoleWindowClass"));
        assert!(!is_terminal("winword.exe", "OpusApp"));
        assert_eq!(paste_keys("mintty.exe"), PasteKeys::ShiftInsert);
        assert_eq!(paste_keys("alacritty.exe"), PasteKeys::CtrlShiftV);
        assert_eq!(paste_keys("winword.exe"), PasteKeys::CtrlV);
    }

    #[test]
    fn chat_apps_and_parts_of_windows_are_special() {
        assert!(enter_sends("slack.exe"));
        assert!(!enter_sends("winword.exe"));
        assert!(is_shell_part("explorer.exe", "Progman"));
        assert!(!is_shell_part("explorer.exe", "CabinetWClass"));
    }

    #[test]
    fn a_whole_line_from_an_editor_is_not_a_selection() {
        assert!(is_whole_line_copy("code.exe", "let a = 1;\n"));
        assert!(!is_whole_line_copy("code.exe", "let a"));
        assert!(!is_whole_line_copy("code.exe", "one\ntwo\n"));
        assert!(!is_whole_line_copy("winword.exe", "A paragraph.\n"));
    }

    #[test]
    fn names_are_what_people_call_the_app() {
        assert_eq!(
            friendly_name("Google Chrome", "Google Chrome", "chrome.exe"),
            "Google Chrome"
        );
        assert_eq!(
            friendly_name(
                "Notepad++ : a free (GNU) source code editor",
                "",
                "notepad++.exe"
            ),
            "Notepad++"
        );
        assert_eq!(friendly_name("Notepad.exe\0", "", "notepad.exe"), "Notepad");
        assert_eq!(
            friendly_name("Windows Explorer", "", "explorer.exe"),
            "File Explorer"
        );
        assert_eq!(
            friendly_name("Electron", "Obsidian", "obsidian.exe"),
            "Obsidian"
        );
        assert_eq!(friendly_name("", " ", "épée.exe"), "Épée");
    }

    #[test]
    fn line_ends_survive_the_round_trip() {
        assert_eq!(to_clipboard("a\nb\r\nc"), "a\r\nb\r\nc");
        assert_eq!(from_app("a\rb\r\nc\n"), "a\nb\nc\n");
    }

    #[test]
    fn typing_keeps_emoji_whole_and_does_not_send_chat_messages() {
        let units: Vec<Stroke> = "😀".encode_utf16().map(Stroke::Unit).collect();
        assert_eq!(strokes("😀", false), units);
        assert_eq!(strokes("\r\n", false), [Stroke::Enter]);
        assert_eq!(strokes("\n\t", true), [Stroke::ShiftEnter, Stroke::Tab]);
    }

    #[test]
    fn backspaces_count_what_people_see() {
        assert_eq!(backspaces("café"), 4);
        assert_eq!(backspaces("cafe\u{301}"), 4);
        assert_eq!(backspaces("a\r\nb"), 3);
        assert_eq!(backspaces("👍🏽 👩\u{200d}💻"), 3);
    }

    #[test]
    fn keeps_what_people_copy_and_skips_dead_handles() {
        const TEXT: u32 = 13;
        const DIB: u32 = 8;
        const FILES: u32 = 15;
        for id in [TEXT, DIB, FILES] {
            assert!(can_keep_format(id, ""));
        }
        for name in [
            "HTML Format",
            "Rich Text Format",
            "PNG",
            "Preferred DropEffect",
        ] {
            assert!(can_keep_format(0xc100, name));
        }
        for id in [1, 2, 3, 7, 9, 14, 0x80, 0x82, 0x8e, 0x200, 0x300] {
            assert!(!can_keep_format(id, ""));
        }
        assert!(!can_keep_format(0xc100, "DataObject"));
    }

    #[test]
    fn altgr_is_one_key() {
        assert_eq!(read_key(0xa2, 0x21d, true), None);
        assert_eq!(
            read_key(0xa5, 0x38, true),
            Some(Raw::Down(TriggerKey::RightAlt))
        );
        // A real left Ctrl is another key.
        assert_eq!(read_key(0xa2, 0x1d, true), Some(Raw::Other));
        assert_eq!(read_key(0xa2, 0x1d, false), None);
        assert_eq!(
            read_key(0xa1, 0x36, false),
            Some(Raw::Up(TriggerKey::RightShift))
        );
        assert_eq!(read_key(u32::from(VK_NOTHING), 0, true), None);
    }

    #[test]
    fn one_switch_is_enough_to_turn_the_microphone_off() {
        let allow = || Some("Allow".to_string());
        assert_eq!(microphone(&[allow(), None, allow()]), MicAccess::Granted);
        assert_eq!(
            microphone(&[allow(), allow(), Some("Deny".into())]),
            MicAccess::Denied
        );
    }

    #[test]
    fn windows_eleven_is_known_by_its_build() {
        assert_eq!(windows_name("Windows 10 Pro", 26_200), "Windows 11");
        assert_eq!(windows_name("Windows 10 Home", 19_045), "Windows 10");
        assert_eq!(
            windows_name("Windows Server 2025", 26_100),
            "Windows Server 2025"
        );
    }

    #[test]
    fn task_manager_can_switch_us_off() {
        assert!(is_startup_disabled(&[3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(!is_startup_disabled(&[2, 0, 0, 0]));
        assert!(!is_startup_disabled(&[]));
    }
}
