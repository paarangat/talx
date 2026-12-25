//! The Talx app: one background process with a pill, a window, a tray icon and shortcuts.

mod app;
mod cli;
mod commands;
mod hotkeys;
mod logfile;
mod notes;
mod session;
mod tray;
mod updates;
mod windows;

use app::Talx;
use cli::Command;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use talx_core::SessionPhase;
use tauri::{AppHandle, Manager, RunEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_window_state::StateFlags;

/// What the main window remembers between starts. Not whether it was open: Talx decides that.
pub(crate) const REMEMBERED: StateFlags =
    StateFlags::SIZE.union(StateFlags::POSITION).union(StateFlags::MAXIMIZED);

pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match cli::parse(&args) {
        Ok(command) => command,
        Err(word) => {
            windows::use_parent_console();
            eprintln!("Talx does not know \"{word}\".\n\n{}", cli::HELP);
            std::process::exit(2);
        }
    };
    if matches!(command, Command::Help | Command::Version) {
        windows::use_parent_console();
        match command {
            Command::Help => print!("{}", cli::HELP),
            _ => println!("Talx {}", env!("CARGO_PKG_VERSION")),
        }
        return;
    }
    windows::prepare();

    let context = tauri::generate_context!();
    let mut builder = tauri::Builder::default()
        // First of all plugins: a second Talx hands its words over and ends here.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            let command = cli::parse(args.get(1..).unwrap_or_default());
            cli::perform(app, command.unwrap_or(Command::Show));
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(REMEMBERED)
                .with_denylist(&[windows::PILL])
                .build(),
        )
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(commands::handler())
        .on_window_event(windows::event)
        // The menu of the tray icon and, on macOS, the one at the top of the screen.
        .on_menu_event(|app, event| tray::chosen(app, event.id().as_ref()))
        .setup(move |app| setup(app.handle(), command));
    if updates::has_key(context.config()) {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .plugin(tauri_nspanel::init())
            .menu(windows::app_menu)
            // Starting Talx must not take the keyboard away. Opening its window does.
            .activate_ignoring_other_apps(false);
    }

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app = match builder.build(context) {
        Ok(app) => app,
        Err(e) => {
            log::error!("could not start: {e}");
            eprintln!("Talx could not start: {e}");
            std::process::exit(1);
        }
    };
    // Here and not in `setup`, where it is too late: a Dock icon could stay behind.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => {
            // The menu bar can lose its icon after a system update or a crash of the bar itself.
            if let Err(e) = tray::create(app) {
                log::warn!("no tray icon: {e}");
            }
            windows::show_main(app, "");
        }
        // No code means the last window closed. Talx stays; `quit` and updates bring a code.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        // Also reached without `quit`, when the computer shuts down.
        RunEvent::Exit => end_recording(app, records, Duration::from_millis(1500)),
        _ => {}
    });
}

fn setup(app: &AppHandle, command: Command) -> Result<(), Box<dyn std::error::Error>> {
    if command == Command::Quit {
        // There was no Talx to quit, so there should be none now.
        app.exit(0);
        return Ok(());
    }
    if let Ok(dir) = app.path().app_log_dir() {
        logfile::start(&dir);
    }
    let handle = app.clone();
    talx_platform::set_main_thread(move |job| drop(handle.run_on_main_thread(job)));

    let talx = match Talx::build(app) {
        Ok(talx) => talx,
        Err(e) => {
            log::error!("could not open the data folder: {e:#}");
            apologise(app, "Talx could not open its data folder. Check that your disk is not full, then start Talx again.");
            return Ok(());
        }
    };
    app.manage(talx.clone());
    let settings = talx.settings();

    if let Err(e) = windows::create(app, &settings) {
        log::error!("no main window: {e}");
        // On Windows a web view that was ended halfway keeps its files for up to a minute.
        apologise(app, "Talx could not open its window. Wait a minute, then start Talx again. If that does not help, restart your computer.");
        return Ok(());
    }
    // Some Linux desktops have no place for tray icons. The pill and the window still work there.
    if let Err(e) = tray::create(app) {
        log::warn!("no tray icon: {e}");
    }
    hotkeys::start(app);
    for problem in hotkeys::apply(app, &settings.shortcuts) {
        log::warn!("shortcut: {}", problem.message);
    }

    // Said again at every start, so a login item that got lost comes back.
    let login = settings.general.launch_at_login;
    std::thread::spawn(move || {
        if let Ok(exe) = std::env::current_exe() {
            talx_platform::set_launch_at_login(login, &exe);
        }
    });

    let quiet = command == Command::Hidden || windows::opened_at_login();
    if !settings.onboarding_done || (command == Command::Show && !quiet) {
        windows::show_main(app, "");
    } else {
        cli::perform(app, command_at_start(command));
    }
    Ok(())
}

/// Nothing runs yet, so there is nothing to stop.
fn command_at_start(command: Command) -> Command {
    match command {
        Command::Toggle | Command::Start | Command::Note => command,
        _ => Command::Hidden,
    }
}

/// There is no app to show. Says why in a system dialog and ends.
fn apologise(app: &AppHandle, why: &str) {
    let handle = app.clone();
    app.dialog().message(why).title("Talx").kind(MessageDialogKind::Error).show(move |_| handle.exit(1));
}

/// Quits. A running recording is ended properly and gets a moment to be written.
pub(crate) fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        windows::hide_main(&app);
        end_recording(&app, |phase| records(phase) || works(phase), Duration::from_secs(8));
        app.exit(0);
    });
}

/// Stops a running recording so its file is complete, and waits while `busy` says so. Words that
/// are not ready in time are found and written to the history at the next start.
fn end_recording(app: &AppHandle, busy: fn(SessionPhase) -> bool, patience: Duration) {
    let Some(talx) = app.try_state::<Arc<Talx>>() else {
        return;
    };
    if records(talx.session.state().phase) {
        talx.session.stop();
    }
    let until = Instant::now() + patience;
    while busy(talx.session.state().phase) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The microphone is on.
pub(crate) fn records(phase: SessionPhase) -> bool {
    matches!(phase, SessionPhase::Starting | SessionPhase::Listening | SessionPhase::Paused)
}

/// Talking is over and the words are on their way.
pub(crate) fn works(phase: SessionPhase) -> bool {
    matches!(phase, SessionPhase::Hearing | SessionPhase::Tidying)
}

/// Runs `f` on the main thread and waits for its answer. `None` when Talx is closing.
pub(crate) fn on_main<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || drop(tx.send(f(&handle)))).ok()?;
    rx.recv().ok()
}
