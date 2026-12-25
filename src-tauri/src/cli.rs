//! `talx toggle` and friends: the way to drive a running Talx from a script, or from the keyboard
//! settings of a desktop that keeps global shortcuts to itself.
//!
//! The words arrive either as our own arguments, or through the single-instance plugin when Talx
//! was already running and somebody started it again.

use crate::{app::Talx, windows};
use std::sync::Arc;
use talx_core::SessionMode;
use tauri::{AppHandle, Manager};

pub const HELP: &str = "\
Talx writes what you say into any app.

Usage: talx [command]

  toggle     Start talking, or stop and write
  start      Start talking
  stop       Stop and write
  cancel     Stop and throw it away
  note       Start talking into a new note, or stop
  show       Open the Talx window
  quit       Close Talx

  --hidden   Start without opening the window
  --help     Show this text
  --version  Show the version

Commands go to the Talx that is already running. If there is none, all but quit start it.
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Hidden,
    Toggle,
    Start,
    Stop,
    Cancel,
    Note,
    Quit,
    Help,
    Version,
}

/// Reads the arguments after the program name. The error is the word that made no sense.
pub fn parse(args: &[String]) -> Result<Command, String> {
    // macOS adds a process number when an app is opened from the Finder.
    let Some(word) = args.iter().find(|a| !a.starts_with("-psn_")) else {
        return Ok(Command::Show);
    };
    match word.trim_start_matches("--") {
        "show" => Ok(Command::Show),
        "hidden" => Ok(Command::Hidden),
        "toggle" => Ok(Command::Toggle),
        "start" => Ok(Command::Start),
        "stop" => Ok(Command::Stop),
        "cancel" => Ok(Command::Cancel),
        "note" => Ok(Command::Note),
        "quit" => Ok(Command::Quit),
        "help" | "-h" => Ok(Command::Help),
        "version" | "-V" => Ok(Command::Version),
        _ => Err(word.clone()),
    }
}

/// Carries out a command in this, the running Talx. Returns at once.
pub fn perform(app: &AppHandle, command: Command) {
    let app = app.clone();
    std::thread::spawn(move || {
        match command {
            Command::Show => return windows::show_main(&app, ""),
            Command::Quit => return crate::quit(&app),
            _ => {}
        }
        let Some(talx) = app.try_state::<Arc<Talx>>() else {
            return;
        };
        let session = &talx.session;
        match command {
            Command::Toggle => session.toggle(SessionMode::HandsFree),
            Command::Note => session.toggle(SessionMode::Note),
            Command::Stop => session.stop(),
            Command::Cancel => session.cancel(),
            // Whatever stood in the way is part of the session state, so the pill already says it.
            Command::Start => drop(session.start(SessionMode::HandsFree, None)),
            Command::Show | Command::Quit | Command::Hidden | Command::Help | Command::Version => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Result<Command, String> {
        parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn reads_what_people_and_systems_pass() {
        assert_eq!(read(&[]), Ok(Command::Show));
        assert_eq!(read(&["-psn_0_12345"]), Ok(Command::Show));
        assert_eq!(read(&["toggle"]), Ok(Command::Toggle));
        assert_eq!(read(&["--toggle"]), Ok(Command::Toggle));
        assert_eq!(read(&["quit"]), Ok(Command::Quit));
        assert_eq!(read(&["--hidden"]), Ok(Command::Hidden));
        assert_eq!(read(&["-h"]), Ok(Command::Help));
        assert_eq!(read(&["tuggle"]), Err("tuggle".into()));
    }
}
