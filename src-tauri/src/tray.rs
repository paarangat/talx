//! The icon in the menu bar or tray, and its menu.

use crate::{app::Talx, cli, records, windows, works};
use parking_lot::Mutex;
use std::sync::Arc;
use talx_core::{Changed, SessionMode, SessionPhase, SessionState};
use tauri::{
    image::Image,
    include_image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Listener, Manager, Wry,
};

const TALK: &str = "talk";
const KEEP_LISTENING: &str = "keep-listening";
const PASTE_LAST: &str = "paste-last";
const OPEN: &str = "open";
pub const SETTINGS: &str = "settings";
pub const QUIT: &str = "quit";
/// Followed by the id of the microphone, or by nothing for the one the system uses.
const MICROPHONE: &str = "microphone:";

/// The parts that change.
struct Tray {
    icon: TrayIcon,
    talk: MenuItem<Wry>,
    keep_listening: MenuItem<Wry>,
    microphones: Submenu<Wry>,
}

/// There is one tray, but it can be made again, and then the old one goes.
static TRAY: Mutex<Option<Tray>> = Mutex::new(None);
static SHOWN: Mutex<View> = Mutex::new(IDLE);

/// What the tray says about a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct View {
    recording: bool,
    talk: &'static str,
    /// Whether there is something to start or stop.
    can_talk: bool,
    can_keep_listening: bool,
    tooltip: &'static str,
}

const IDLE: View = View {
    recording: false,
    talk: "Start talking",
    can_talk: true,
    can_keep_listening: true,
    tooltip: "Talx",
};

fn view(phase: SessionPhase) -> View {
    if records(phase) {
        let tooltip = if phase == SessionPhase::Paused { "Talx is paused" } else { "Talx is listening" };
        View { recording: true, talk: "Stop and write", can_talk: true, can_keep_listening: false, tooltip }
    } else if works(phase) {
        View {
            talk: "Writing…",
            can_talk: false,
            can_keep_listening: false,
            tooltip: "Talx is writing",
            ..IDLE
        }
    } else {
        IDLE
    }
}

/// Makes the icon. On the main thread. Called again when macOS may have lost it.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let again = TRAY.lock().take().is_some();
    let now = *SHOWN.lock();

    let item = |id: &str, text: &str, on: bool| MenuItem::with_id(app, id, text, on, None::<&str>);
    let talk = item(TALK, now.talk, now.can_talk)?;
    let keep_listening = item(KEEP_LISTENING, "Keep listening", now.can_keep_listening)?;
    let microphones = Submenu::new(app, "Microphone", true)?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &talk,
            &keep_listening,
            &item(PASTE_LAST, "Paste last text", true)?,
            &line()?,
            &microphones,
            &line()?,
            &item(OPEN, "Open Talx", true)?,
            &item(SETTINGS, "Settings…", true)?,
            &line()?,
            &item(QUIT, "Quit Talx", true)?,
        ],
    )?;
    let icon = TrayIconBuilder::with_id("talx")
        .icon(picture(now.recording))
        .icon_as_template(true)
        .tooltip(now.tooltip)
        .menu(&menu)
        // Windows people expect the app from a left click and the menu from a right click.
        .show_menu_on_left_click(!cfg!(windows))
        .on_tray_icon_event(|tray, event| {
            let left = MouseButton::Left;
            let up = MouseButtonState::Up;
            if matches!(event, TrayIconEvent::Click { button, button_state, .. } if button == left && button_state == up)
                && cfg!(windows)
            {
                windows::show_main(tray.app_handle(), "");
            }
        })
        .build(app)?;
    *TRAY.lock() = Some(Tray { icon, talk, keep_listening, microphones });

    fill_microphones(app);
    if !again {
        for event in ["settings", "changed"] {
            let handle = app.clone();
            app.listen_any(event, move |event| {
                let news = serde_json::from_str::<Changed>(event.payload());
                if news.map_or(true, |what| what == Changed::Microphones) {
                    fill_microphones(&handle);
                }
            });
        }
    }
    Ok(())
}

/// Carries out what was chosen in the menu.
pub fn chosen(app: &AppHandle, id: &str) {
    match id {
        TALK => cli::perform(app, cli::Command::Toggle),
        OPEN => windows::show_main(app, ""),
        SETTINGS => windows::show_main(app, "settings"),
        QUIT => crate::quit(app),
        KEEP_LISTENING => with_talx(app, |talx| talx.session.toggle(SessionMode::KeepListening)),
        PASTE_LAST => with_talx(app, |talx| talx.session.paste_last()),
        _ => {
            if let Some(microphone) = id.strip_prefix(MICROPHONE) {
                let microphone = Some(microphone.to_owned()).filter(|m| !m.is_empty());
                with_talx(app, move |talx| {
                    let mut settings = (*talx.settings()).clone();
                    settings.capture.microphone = microphone;
                    if let Err(problem) = talx.save_settings(settings) {
                        log::warn!("microphone not saved: {}", problem.message);
                    }
                });
            }
        }
    }
}

/// Not on the main thread, which has windows to draw.
fn with_talx(app: &AppHandle, f: impl FnOnce(&Arc<Talx>) + Send + 'static) {
    if let Some(talx) = app.try_state::<Arc<Talx>>() {
        let talx = talx.inner().clone();
        std::thread::spawn(move || f(&talx));
    }
}

pub fn session_changed(app: &AppHandle, state: &SessionState) {
    let next = view(state.phase);
    let before = std::mem::replace(&mut *SHOWN.lock(), next);
    if before == next {
        return;
    }
    let _ = app.run_on_main_thread(move || {
        // Read again: by now it may have changed once more.
        let now = *SHOWN.lock();
        if let Some(tray) = &*TRAY.lock() {
            if let Err(e) = tray.show(now) {
                log::warn!("the tray icon did not change: {e}");
            }
        }
    });
}

impl Tray {
    fn show(&self, now: View) -> tauri::Result<()> {
        self.talk.set_text(now.talk)?;
        self.talk.set_enabled(now.can_talk)?;
        self.keep_listening.set_enabled(now.can_keep_listening)?;
        self.icon.set_icon_with_as_template(Some(picture(now.recording)), true)?;
        self.icon.set_tooltip(Some(now.tooltip))
    }
}

/// Asks for the microphones in a thread, because some drivers take their time.
fn fill_microphones(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(talx) = app.try_state::<Arc<Talx>>() else {
            return;
        };
        let chosen = talx.settings().capture.microphone.clone().unwrap_or_default();
        let mut entries = vec![(String::new(), "Same as the system".to_owned())];
        entries.extend(talx_engine::audio::microphones().into_iter().map(|m| (m.id, m.name)));
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let tray = TRAY.lock();
            let Some(tray) = &*tray else {
                return;
            };
            if let Err(e) = list(&handle, &tray.microphones, &entries, &chosen) {
                log::warn!("microphones are missing in the tray menu: {e}");
            }
        });
    });
}

fn list(
    app: &AppHandle,
    menu: &Submenu<Wry>,
    entries: &[(String, String)],
    chosen: &str,
) -> tauri::Result<()> {
    while menu.remove_at(0)?.is_some() {}
    for (id, name) in entries {
        let id_in_menu = format!("{MICROPHONE}{id}");
        menu.append(&CheckMenuItem::with_id(app, id_in_menu, name, true, id == chosen, None::<&str>)?)?;
    }
    Ok(())
}

/// macOS colours the shape itself to suit the menu bar. Elsewhere the icon brings its own ground,
/// so it can be seen on light and dark bars.
fn picture(recording: bool) -> Image<'static> {
    #[cfg(target_os = "macos")]
    let (idle, live) =
        (include_image!("icons/tray/idle-template.png"), include_image!("icons/tray/recording-template.png"));
    #[cfg(not(target_os = "macos"))]
    let (idle, live) = (include_image!("icons/tray/idle.png"), include_image!("icons/tray/recording.png"));
    if recording {
        live
    } else {
        idle
    }
}
