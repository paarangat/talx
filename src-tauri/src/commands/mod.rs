//! What the interface can ask for. The list, the names and the arguments are the same as in
//! `src/lib/ipc.ts`; a test compares them. Commands check what they are given and hand over to
//! the part of Talx that does the work.

mod history;
mod models;
mod notes;
mod settings;
mod system;
mod talking;
mod vocabulary;

pub use system::look_at_permissions;

use crate::app::Talx;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use talx_core::{Problem, ProblemKind};
use talx_engine::problem;
use tauri::ipc::Invoke;

type App<'a> = tauri::State<'a, Arc<Talx>>;
type Answer<T> = Result<T, Problem>;

macro_rules! commands {
    ($($module:ident: $($name:ident)+;)+) => {
        pub fn handler() -> impl Fn(Invoke) -> bool {
            tauri::generate_handler![$($($module::$name),+),+]
        }

        #[cfg(test)]
        const NAMES: &[&str] = &[$($(stringify!($name)),+),+];
    };
}

commands! {
    settings: get_settings save_settings check_shortcut pause_shortcuts list_running_apps;
    talking: session_state start_dictation stop_dictation cancel_dictation undo_cancel pause_dictation dismiss_session;
    history: list_dictations get_dictation set_dictation_text put_back retry_dictation restyle_dictation copy_text
        paste_dictation delete_dictations restore_dictations clear_history recording_path get_stats list_days;
    notes: list_notes get_note create_note save_note pin_note delete_note restore_note act_on_note transcribe_file
        export_note;
    vocabulary: list_words save_word delete_word teach_word import_words export_words list_snippets save_snippet
        delete_snippet list_styles save_style delete_style preview_style;
    models: list_models download_model cancel_download delete_model list_providers save_key delete_key check_provider;
    system: list_microphones test_microphone get_permissions request_permission open_system_pane app_info
        open_data_folder export_data import_data erase_everything check_for_update install_update show_main quit pill_size;
}

/// Runs something slow where it holds up nobody else.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Answer<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| problem(ProblemKind::Unknown, "Something went wrong inside Talx. Try again."))
}

fn wrong(message: &str) -> Problem {
    problem(ProblemKind::Unknown, message)
}

fn write_file(path: &str, content: &str) -> Answer<()> {
    std::fs::write(Path::new(path), content).map_err(|e| file_problem(&e))
}

/// Reads a text file somebody chose, in whatever encoding: a strange letter is better than none.
fn read_text(path: &str) -> Answer<String> {
    const LARGEST: u64 = 512 * 1024 * 1024;
    let size = std::fs::metadata(path).map_err(|e| file_problem(&e))?.len();
    if size > LARGEST {
        return Err(wrong("This file is too large to be the right one. Choose another file."));
    }
    let bytes = std::fs::read(path).map_err(|e| file_problem(&e))?;
    Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string())
}

fn file_problem(e: &std::io::Error) -> Problem {
    log::warn!("a file could not be used: {}", e.kind());
    match e.kind() {
        ErrorKind::StorageFull => {
            problem(ProblemKind::StorageFull, "Your disk is full. Make some room, then try again.")
        }
        ErrorKind::NotFound => wrong("Talx could not find this file or folder. Choose another one."),
        ErrorKind::PermissionDenied => wrong("Talx is not allowed to use this file. Choose another place."),
        _ => wrong("Talx could not use this file. Choose another place."),
    }
}

#[cfg(test)]
mod tests {
    use super::NAMES;
    use std::collections::BTreeMap;

    const RUST: [&str; 7] = [
        include_str!("history.rs"),
        include_str!("models.rs"),
        include_str!("notes.rs"),
        include_str!("settings.rs"),
        include_str!("system.rs"),
        include_str!("talking.rs"),
        include_str!("vocabulary.rs"),
    ];

    /// Command names with their arguments, as the interface knows them.
    fn expected() -> BTreeMap<String, Vec<String>> {
        let ipc = include_str!("../../../src/lib/ipc.ts");
        let list = ipc.split("export interface Commands {").nth(1).unwrap().split("\n}").next().unwrap();
        let lines = list.lines().filter_map(|l| l.trim().split_once(": ["));
        let commands = lines.map(|(name, rest)| {
            let args = rest.strip_prefix("{ ").and_then(|r| r.split(" }").next()).unwrap_or_default();
            let mut args: Vec<_> = args
                .split("; ")
                .filter_map(|a| a.split_once(':'))
                .map(|(name, _)| name.to_string())
                .collect();
            args.sort();
            (name.to_string(), args)
        });
        commands.collect()
    }

    /// The arguments of a command here, spelled as Tauri expects them from the interface.
    fn arguments(name: &str) -> Vec<String> {
        let start = format!(" fn {name}(");
        let rest = RUST.iter().find_map(|file| file.split(&start).nth(1)).expect(name);
        let list = rest.split(") ").next().unwrap();
        let names = list.split(',').filter_map(|a| a.trim().split_once(": "));
        let from_outside =
            names.filter(|(_, kind)| !["App<", "AppHandle"].iter().any(|t| kind.starts_with(t)));
        let mut names: Vec<_> = from_outside.map(|(name, _)| camel(name)).collect();
        names.sort();
        names
    }

    fn camel(name: &str) -> String {
        let mut words = name.split('_');
        let first = words.next().unwrap_or_default().to_string();
        words.fold(first, |all, word| all + &word[..1].to_uppercase() + &word[1..])
    }

    #[test]
    fn the_interface_and_the_app_know_the_same_commands() {
        let expected = expected();
        assert!(expected.len() > 60, "the list in ipc.ts was not found");
        let mut names = NAMES.to_vec();
        names.sort_unstable();
        assert_eq!(names, expected.keys().map(String::as_str).collect::<Vec<_>>());
        for (name, args) in &expected {
            assert_eq!(&arguments(name), args, "arguments of {name}");
        }
    }
}
