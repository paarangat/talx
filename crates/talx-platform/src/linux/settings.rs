//! Opens the settings of the desktop. Every desktop has its own program with its own page names.

use super::session::{Desktop, Session};
use super::tools;
use talx_core::SystemPane;

type Call = (&'static str, &'static [&'static str]);

pub fn open_pane(session: &Session, pane: SystemPane) {
    let calls = calls(session.desktop, pane);
    if !calls.iter().any(|(program, args)| tools::open(program, args)) {
        log::warn!("found no settings program for {pane:?}");
    }
}

/// The first one that is installed is used.
fn calls(desktop: Desktop, pane: SystemPane) -> Vec<Call> {
    let sound: &[Call] = match desktop {
        Desktop::Gnome => &[("gnome-control-center", &["sound"])],
        Desktop::Kde => &[("systemsettings", &["kcm_pulseaudio"]), ("systemsettings5", &["kcm_pulseaudio"])],
        Desktop::Cinnamon => &[("cinnamon-settings", &["sound"])],
        Desktop::Mate => &[("mate-volume-control", &[])],
        Desktop::Cosmic => &[("cosmic-settings", &["sound"])],
        Desktop::Pantheon => &[("xdg-open", &["settings://sound"])],
        Desktop::Sway | Desktop::Hyprland | Desktop::Xfce | Desktop::Other => &[],
    };
    let shortcuts: &[Call] = match desktop {
        Desktop::Gnome => &[("gnome-control-center", &["keyboard"])],
        Desktop::Kde => &[("systemsettings", &["kcm_keys"]), ("systemsettings5", &["kcm_keys"])],
        Desktop::Cinnamon => &[("cinnamon-settings", &["keyboard"])],
        Desktop::Xfce => &[("xfce4-keyboard-settings", &[])],
        Desktop::Mate => &[("mate-keybinding-properties", &[])],
        Desktop::Cosmic => &[("cosmic-settings", &["keyboard"])],
        Desktop::Pantheon => &[("xdg-open", &["settings://input/keyboard"])],
        // Their shortcuts live in a text file.
        Desktop::Sway | Desktop::Hyprland | Desktop::Other => &[],
    };
    match pane {
        SystemPane::Microphone => {
            let mixers: &[Call] =
                &[("pavucontrol", &["--tab=4"]), ("pwvucontrol", &[]), ("pavucontrol-qt", &[])];
            [sound, mixers].concat()
        }
        SystemPane::Keyboard | SystemPane::KeyListening => shortcuts.to_vec(),
        // Linux has no page for this: it depends on what is installed.
        SystemPane::Typing => Vec::new(),
    }
}
