use super::{aside, read_text, write_file, wrong, Answer, App};
use crate::app::{Talx, MAIN_WINDOW, PLATFORM};
use crate::session::store_problem;
use crate::{hotkeys, notes, updates, windows};
use parking_lot::Mutex;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use talx_core::*;
use talx_engine::audio::{self, Captured, Meter};
use tauri::{command, AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

#[command]
pub async fn list_microphones() -> Answer<Vec<Microphone>> {
    aside(audio::microphones).await
}

#[command]
pub async fn test_microphone(app: AppHandle, talx: App<'_>, on: bool) -> Answer<()> {
    let talx = talx.inner().clone();
    aside(move || {
        // A recording sends levels anyway, and must not lose its microphone to a test.
        if !on || crate::records(talx.session.state().phase) {
            talx.meter.lock().take();
            return Ok(());
        }
        let handle = app.clone();
        let meter = Meter::start(&talx.settings().capture, move |captured| {
            let _ = match captured {
                Captured::Level(level) => handle.emit("level", level),
                Captured::Lost(problem) => handle.emit("test-failed", problem),
                _ => Ok(()),
            };
        })?;
        let already = talx.meter.lock().replace(meter).is_some();
        if !already {
            std::thread::spawn(move || end_forgotten_test(&app, &talx));
        }
        Ok(())
    })
    .await?
}

/// The microphone must not stay on after somebody closed the window in the middle of a test.
fn end_forgotten_test(app: &AppHandle, talx: &Talx) {
    while talx.meter.lock().is_some() {
        std::thread::sleep(Duration::from_secs(1));
        let open = app.get_webview_window(MAIN_WINDOW).is_some_and(|w| w.is_visible().unwrap_or(false));
        if !open {
            talx.meter.lock().take();
        }
    }
}

#[command]
pub async fn get_permissions() -> Answer<Permissions> {
    aside(talx_platform::permissions).await
}

#[command]
pub async fn request_permission(app: AppHandle, pane: SystemPane) -> Answer<()> {
    aside(move || {
        watch_permissions(&app);
        talx_platform::request_permission(pane);
    })
    .await
}

#[command]
pub async fn open_system_pane(app: AppHandle, pane: SystemPane) -> Answer<()> {
    aside(move || {
        watch_permissions(&app);
        talx_platform::open_pane(pane);
    })
    .await
}

/// No system tells an app that a permission was given, so Talx looks for a while.
fn watch_permissions(app: &AppHandle) {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    if WATCHING.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        for _ in 0..180 {
            std::thread::sleep(Duration::from_secs(1));
            look_at_permissions(&app);
        }
        WATCHING.store(false, Ordering::Release);
    });
}

/// Tells the windows how the permissions stand if that is news. Also asked when somebody comes back
/// to Talx, however long they were away. Not for the main thread: it asks the system and may wait.
pub fn look_at_permissions(app: &AppHandle) {
    static TOLD: Mutex<Option<Permissions>> = Mutex::new(None);
    let mut told = TOLD.lock();
    let now = talx_platform::permissions();
    if told.as_ref() == Some(&now) {
        return;
    }
    let _ = app.emit("permissions", &now);
    let _ = app.emit("changed", Changed::Permissions);
    hotkeys::refresh(app);
    *told = Some(now);
}

#[command]
pub async fn app_info(app: AppHandle, talx: App<'_>) -> Answer<AppInfo> {
    let version = app.package_info().version.to_string();
    let data_dir = talx.data_dir.to_string_lossy().into_owned();
    aside(move || AppInfo {
        version,
        platform: PLATFORM,
        system: talx_platform::system_name(),
        global_shortcuts: talx_platform::has_global_shortcuts(),
        new_paste_permission: talx_platform::new_paste_permission(),
        data_dir,
        computer: talx_platform::computer_name(),
    })
    .await
}

#[command(async)]
pub fn open_data_folder(app: AppHandle, talx: App<'_>) -> Answer<()> {
    app.opener().open_path(talx.data_dir.to_string_lossy(), None::<&str>).map_err(|e| {
        log::warn!("could not open the data folder: {e}");
        wrong("Your system did not open the folder. You can find its place under About.")
    })
}

#[command]
pub async fn export_data(talx: App<'_>, path: String) -> Answer<()> {
    let store = talx.store.clone();
    aside(move || write_file(&path, &store.export_all().map_err(store_problem)?)).await?
}

#[command]
pub async fn import_data(talx: App<'_>, path: String) -> Answer<ImportReport> {
    let talx = talx.inner().clone();
    aside(move || {
        let report = talx.store.import_all(&read_text(&path)?).map_err(store_problem)?;
        talx.reload_settings();
        talx.write_all_notes();
        talx.everything_changed();
        Ok(report)
    })
    .await?
}

#[command]
pub async fn erase_everything(talx: App<'_>) -> Answer<()> {
    let talx = talx.inner().clone();
    aside(move || erase(&talx)).await?
}

fn erase(talx: &Arc<Talx>) -> Answer<()> {
    talx.session.cancel();
    talx.session.dismiss();
    if let Some(folder) = &talx.settings().notes.markdown_folder {
        for note in talx.store.notes("").unwrap_or_default() {
            let _ = notes::unmirror(Path::new(folder), &note.id);
        }
    }
    talx.store.erase_everything().map_err(store_problem)?;
    let mut left_over = false;
    for file in std::fs::read_dir(talx.audio_dir()).into_iter().flatten().flatten() {
        left_over |= std::fs::remove_file(file.path()).is_err();
    }
    use ProviderId::*;
    for provider in [
        Groq,
        Openai,
        Deepgram,
        Elevenlabs,
        Assemblyai,
        Soniox,
        Mistral,
        Gemini,
        Anthropic,
        Openrouter,
        Ollama,
        LmStudio,
        LlamaServer,
        Custom,
    ] {
        if talx.engine.keys().has(provider) {
            left_over |= talx.engine.keys().delete(provider).is_err();
        }
    }
    talx.reload_settings();
    talx.everything_changed();
    if left_over {
        return Err(wrong("Some recordings or keys could not be erased. Close other apps that may use them, then try again."));
    }
    Ok(())
}

#[command]
pub async fn check_for_update(app: AppHandle) -> Answer<Option<UpdateInfo>> {
    updates::check(&app).await
}

#[command]
pub async fn install_update(app: AppHandle) -> Answer<()> {
    updates::install(&app).await
}

#[command(async)]
pub fn show_main(app: AppHandle, to: String) {
    windows::show_main(&app, &to);
}

#[command(async)]
pub fn quit(app: AppHandle) {
    crate::quit(&app);
}

#[command(async)]
pub fn pill_size(app: AppHandle, width: f64, height: f64) {
    windows::pill_size(&app, width, height);
}
