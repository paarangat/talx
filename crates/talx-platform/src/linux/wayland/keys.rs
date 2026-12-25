//! Helpers that can press keys on Wayland. `wtype` asks the compositor, which GNOME and KDE refuse.
//! `dotool` and `ydotool` pretend to be a keyboard, which works everywhere but has to be allowed.
//!
//! `kwtype`, a helper for KDE, is left out on purpose: it takes text only on the command line,
//! where every user of the computer can read it.

use crate::system::chord::Chord;
use crate::system::session::Session;
use crate::system::tools::{self, TIMEOUT};
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typer {
    Wtype,
    Dotool,
    /// `socket` is where its background service listens. The first versions worked without one.
    Ydotool {
        spelling: Spelling,
        socket: Option<PathBuf>,
    },
}

/// `ydotool` changed how it wants to hear about keys in version 1. Debian and Ubuntu shipped the
/// old one for years.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelling {
    /// `ctrl+v`
    Names,
    /// `29:1 47:1 47:0 29:0`
    Codes,
}

/// What is there, before we know whether it can be used.
struct Found {
    wtype: bool,
    dotool: bool,
    ydotool: Option<Spelling>,
    /// Whether this user may pretend to be a keyboard.
    may_be_keyboard: bool,
    socket: Option<PathBuf>,
}

/// All helpers that should work here, best first. Quick enough to ask again and again: the user
/// may be installing one right now.
pub fn usable(session: &Session) -> Vec<Typer> {
    let (dotool, ydotool) = (tools::has("dotool"), tools::has("ydotool"));
    let found = Found {
        wtype: tools::has("wtype"),
        dotool,
        ydotool: ydotool.then(ydotool_spelling),
        may_be_keyboard: (dotool || ydotool)
            && std::fs::OpenOptions::new().write(true).open("/dev/uinput").is_ok(),
        socket: ydotool.then(ydotool_socket).flatten(),
    };
    pick(session.takes_virtual_keyboards(), found)
}

fn pick(takes_virtual_keyboards: bool, found: Found) -> Vec<Typer> {
    let wtype = (found.wtype && takes_virtual_keyboards).then_some(Typer::Wtype);
    let dotool = (found.dotool && found.may_be_keyboard).then_some(Typer::Dotool);
    let ydotool = found.ydotool.and_then(|spelling| {
        let works = found.socket.is_some() || (spelling == Spelling::Names && found.may_be_keyboard);
        works.then_some(Typer::Ydotool { spelling, socket: found.socket })
    });
    [wtype, dotool, ydotool].into_iter().flatten().collect()
}

/// Presses `chord` with the first helper that manages to.
pub fn press(typers: &[Typer], chord: Chord) -> bool {
    typers.iter().any(|typer| match typer {
        Typer::Wtype => tools::run("wtype", &chord.for_wtype()),
        Typer::Dotool => {
            tools::feed("dotool", &[], format!("key {}\n", chord.with_plus()).as_bytes(), TIMEOUT)
        }
        Typer::Ydotool { spelling, socket } => {
            let socket = socket.as_ref().map(|socket| format!("YDOTOOL_SOCKET={}", socket.display()));
            let keys = match spelling {
                Spelling::Names => vec![chord.with_plus()],
                Spelling::Codes => chord.as_key_codes(),
            };
            let start = socket.as_deref().into_iter().chain(["ydotool", "key"]);
            tools::run("env", &start.chain(keys.iter().map(String::as_str)).collect::<Vec<_>>())
        }
    })
}

/// Only `wtype` can: it brings its own keyboard layout, so every letter exists.
pub fn type_text(text: &str) -> bool {
    let letters = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    tools::feed("wtype", &["-"], text.as_bytes(), TIMEOUT + Duration::from_millis(5).saturating_mul(letters))
}

fn ydotool_spelling() -> Spelling {
    static SPELLING: OnceLock<Spelling> = OnceLock::new();
    *SPELLING.get_or_init(|| {
        // Some versions print their help as an error, and end with one.
        let help = tools::read_text("sh", &["-c", "ydotool key --help 2>&1; true"]).unwrap_or_default();
        spelling_in(&help)
    })
}

fn spelling_in(help: &str) -> Spelling {
    let names = help.contains("separated by plus") || help.contains("<key sequence>");
    if names && !help.contains("keycode") {
        Spelling::Names
    } else {
        Spelling::Codes
    }
}

/// `ydotool` looks in one place only, and services on some systems listen in another.
fn ydotool_socket() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(socket) = var("YDOTOOL_SOCKET") {
        return Some(socket).filter(|socket| somebody_listens(socket));
    }
    let own = var("XDG_RUNTIME_DIR").map(|dir| dir.join(".ydotool_socket"));
    let shared = ["/tmp/.ydotool_socket", "/run/ydotoold/socket"].map(PathBuf::from);
    own.into_iter().chain(shared).find(|socket| somebody_listens(socket))
}

fn somebody_listens(socket: &Path) -> bool {
    let datagram = UnixDatagram::unbound().and_then(|unbound| unbound.connect(socket));
    datagram.is_ok() || UnixStream::connect(socket).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found { wtype: false, dotool: false, ydotool: None, may_be_keyboard: false, socket: None }
    }

    #[test]
    fn only_helpers_that_work_here_are_used() {
        // GNOME and KDE refuse wtype, so having it installed changes nothing there.
        assert_eq!(pick(false, Found { wtype: true, ..found() }), []);
        assert_eq!(pick(true, Found { wtype: true, ..found() }), [Typer::Wtype]);
        // Installed, but this user may not be a keyboard.
        assert_eq!(pick(false, Found { dotool: true, ..found() }), []);
        assert_eq!(pick(false, Found { dotool: true, may_be_keyboard: true, ..found() }), [Typer::Dotool]);
        // The new ydotool needs its service, the old one does not.
        let new = Found { ydotool: Some(Spelling::Codes), may_be_keyboard: true, ..found() };
        assert_eq!(pick(false, new), []);
        let old = Found { ydotool: Some(Spelling::Names), may_be_keyboard: true, ..found() };
        assert_eq!(pick(false, old), [Typer::Ydotool { spelling: Spelling::Names, socket: None }]);
    }

    #[test]
    fn both_versions_of_ydotool_are_told_apart() {
        let old = "Usage: key [--delay <ms>] <key sequence> ...\nEach key sequence can be any number of modifiers and keys, separated by plus (+)\nFor example: alt+r Alt+F4";
        let new = "Usage: key [OPTION]... [KEYCODES]...\nEmit key events.\nSince there's no way to know how many keyboard layouts are there in the world, we're using raw keycodes now.\nSyntax: <keycode>:<pressed>";
        assert_eq!(spelling_in(old), Spelling::Names);
        assert_eq!(spelling_in(new), Spelling::Codes);
        assert_eq!(spelling_in(""), Spelling::Codes);
    }

    #[test]
    fn a_service_counts_only_while_it_runs() {
        let socket = std::env::temp_dir().join(format!("talx-ydotool-{}", std::process::id()));
        let service = UnixDatagram::bind(&socket).unwrap();
        assert!(somebody_listens(&socket));
        drop(service);
        assert!(!somebody_listens(&socket));
        std::fs::remove_file(&socket).unwrap();
    }
}
