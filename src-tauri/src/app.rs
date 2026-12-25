//! The one object everything hangs on: settings, storage, engine and session.

mod settings;

pub use settings::others as other_shortcuts;

use crate::session::{store_problem, LiveWorld, Session, World};
use crate::{hotkeys, notes, windows};
use anyhow::Context;
use parking_lot::{Mutex, RwLock};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime};
use talx_core::store::{Store, StoreError};
use talx_core::*;
use talx_engine::audio::{watch_microphones, Meter};
use talx_engine::{problem, Engine, EngineConfig};
use tauri::{AppHandle, Emitter, Manager};

pub type SharedSettings = Arc<RwLock<Arc<Settings>>>;
/// The running microphone test, if there is one.
pub type SharedMeter = Arc<Mutex<Option<Meter>>>;

pub struct Talx {
    pub app: AppHandle,
    pub store: Store,
    pub engine: Engine,
    pub session: Session,
    pub world: Arc<dyn World>,
    pub data_dir: PathBuf,
    pub meter: SharedMeter,
    settings: SharedSettings,
    /// Two windows can save at the same time; what follows from one must be done before the next.
    saving: Mutex<()>,
}

impl Talx {
    /// Opens the data folder and starts everything that runs without a window. Fails only when
    /// the folder cannot be used.
    pub fn build(app: &AppHandle) -> anyhow::Result<Arc<Self>> {
        let started = SystemTime::now();
        let data_dir = app.path().app_data_dir().context("no data folder")?;
        let audio_dir = data_dir.join("audio");
        std::fs::create_dir_all(&audio_dir).context("no folder for recordings")?;
        // Playing a recording is all the interface may do with files.
        app.asset_protocol_scope()
            .allow_directory(&audio_dir, false)
            .context("recordings cannot be played")?;
        let store = Store::open(&data_dir).context("no database")?;
        let settings: SharedSettings = Arc::new(RwLock::new(Arc::new(store.settings())));

        let runtime = tauri::async_runtime::handle().inner().clone();
        let _inside = runtime.enter();
        let config = EngineConfig {
            data_dir: data_dir.clone(),
            resource_dir: app.path().resource_dir().context("no resource folder")?.join("resources"),
            worker_exe: std::env::current_exe().context("where is Talx?")?,
        };
        let handle = app.clone();
        let engine = Engine::new(config, move |model: LocalModel| {
            let moving = matches!(model.state, ModelState::Downloading | ModelState::Checking);
            let _ = handle.emit("model", &model);
            if !moving {
                let _ = handle.emit("changed", Changed::Models);
            }
        });
        engine.local().set_keep_ready(settings.read().speech.keep_ready_minutes);

        let meter = SharedMeter::default();
        let world: Arc<dyn World> = Arc::new(LiveWorld {
            app: app.clone(),
            engine: engine.clone(),
            settings: settings.clone(),
            data_dir: data_dir.clone(),
            meter: meter.clone(),
        });
        // Before anything can be recorded, or a new recording would look like a lost one.
        let pending = store.pending_dictations().unwrap_or_default();
        let session =
            Session::new(world.clone(), store.clone(), audio_dir, runtime.clone()).context("no session")?;

        let saving = Mutex::default();
        let talx = Arc::new(Self {
            app: app.clone(),
            store,
            engine,
            session,
            world,
            data_dir,
            meter,
            settings,
            saving,
        });
        talx.session.recover(pending);
        talx.engine.rehearse(&talx.settings().speech);
        let handle = app.clone();
        watch_microphones(move || drop(handle.emit("changed", Changed::Microphones)));
        let weak = Arc::downgrade(&talx);
        std::thread::Builder::new().name("talx-chores".into()).spawn(move || chores(&weak, started))?;
        Ok(talx)
    }

    pub fn settings(&self) -> Arc<Settings> {
        self.settings.read().clone()
    }

    /// Checks, stores and applies. Waits for the main thread, so never call it from there.
    pub fn save_settings(self: &Arc<Self>, wanted: Settings) -> Result<Settings, Problem> {
        let _one_at_a_time = self.saving.lock();
        let before = self.settings();
        let new = settings::checked(wanted, &before)?;
        for keys in settings::changed_shortcuts(&before.shortcuts, &new.shortcuts) {
            if !hotkeys::can_register(&self.app, keys) {
                return Err(shortcut_taken());
            }
        }
        if new.general.launch_at_login != before.general.launch_at_login {
            let exe = std::env::current_exe().unwrap_or_default();
            if !talx_platform::set_launch_at_login(new.general.launch_at_login, &exe) {
                let message = "Your system did not let Talx change whether it starts when you log in.";
                return Err(problem(ProblemKind::Unknown, message));
            }
        }
        self.store.save_settings(&new).map_err(store_problem)?;
        self.adopt(&before, new.clone());
        Ok(new)
    }

    /// After an import, or after everything was erased.
    pub fn reload_settings(self: &Arc<Self>) {
        let _one_at_a_time = self.saving.lock();
        self.adopt(&self.settings(), self.store.settings());
    }

    fn adopt(self: &Arc<Self>, before: &Settings, new: Settings) {
        let new = Arc::new(new);
        *self.settings.write() = new.clone();
        let _ = self.app.emit("settings", &*new);
        windows::settings_changed(&self.app, &new);
        if new.shortcuts != before.shortcuts {
            for problem in hotkeys::apply(&self.app, &new.shortcuts) {
                log::warn!("shortcut: {}", problem.message);
            }
        }
        if new.speech.keep_ready_minutes != before.speech.keep_ready_minutes {
            self.engine.local().set_keep_ready(new.speech.keep_ready_minutes);
        }
        let model = |s: &Settings| (s.speech.place, s.speech.local_model.clone());
        if model(&new) != model(before) {
            self.engine.rehearse(&new.speech);
        }
        let kept = |s: &Settings| (s.privacy.history, s.privacy.audio);
        let sweep = kept(&new) != kept(before);
        let write_notes = new.notes.markdown_folder.is_some() && new.notes != before.notes;
        if sweep || write_notes {
            let talx = self.clone();
            std::thread::spawn(move || {
                if sweep {
                    talx.sweep();
                }
                if write_notes {
                    talx.write_all_notes();
                }
            });
        }
    }

    pub fn changed(&self, what: Changed) {
        let _ = self.app.emit("changed", what);
    }

    pub fn everything_changed(&self) {
        use Changed::*;
        for what in [History, Notes, Dictionary, Snippets, Styles, Providers] {
            self.changed(what);
        }
    }

    /// Where a recording is, whether it exists or not. `None` for an id that is not one, such as
    /// a path that leads somewhere else.
    pub fn audio_path(&self, id: &str) -> Option<PathBuf> {
        is_id(id).then(|| self.audio_dir().join(format!("{id}.wav")))
    }

    pub fn audio_dir(&self) -> PathBuf {
        self.data_dir.join("audio")
    }

    /// Erases what is older than the settings allow, with its recordings.
    pub fn sweep(&self) {
        match self.store.sweep(&self.settings().privacy, now_ms()) {
            Ok(ids) => ids.iter().filter_map(|id| self.audio_path(id)).for_each(|path| remove(&path)),
            Err(e) => log::error!("could not erase old entries: {e}"),
        }
        self.changed(Changed::History);
        self.changed(Changed::Notes);
    }

    /// Brings the folder with Markdown files up to date.
    pub fn write_all_notes(&self) {
        let settings = self.settings();
        for summary in self.store.notes("").unwrap_or_default() {
            if let Ok(note) = self.store.note(&summary.id) {
                notes::keep_file(&settings, &note);
            }
        }
    }

    /// Recordings nobody refers to: a crash can leave them between the file and the database.
    fn remove_orphans(&self, started: SystemTime) {
        for path in std::fs::read_dir(self.audio_dir()).into_iter().flatten().flatten().map(|f| f.path()) {
            let older = path.metadata().and_then(|m| m.modified()).is_ok_and(|at| at < started);
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            // The file is there, so this only tells the database what is true, or that it has
            // never heard of it.
            if older && matches!(self.store.set_has_audio(id, true), Err(StoreError::NotFound)) {
                remove(&path);
            }
        }
    }

    /// Recordings cancelled just before Talx was closed. Nobody can undo that any more.
    fn forget_cancelled(&self, started: SystemTime) {
        let before = started.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let recent = DictationQuery { text: String::new(), before: Some(before), since: None, limit: 50 };
        let rows = self.store.dictations(&recent).unwrap_or_default();
        let cancelled = rows.into_iter().filter(|d| d.status == DictationStatus::Cancelled);
        if let Err(e) = self.store.delete_dictations(&cancelled.map(|d| d.id).collect::<Vec<_>>()) {
            log::error!("could not delete cancelled recordings: {e}");
        }
    }

    /// Before 1.0 the keys were in the database, readable for everybody. They leave it only when
    /// all of them are in the keychain.
    fn move_old_keys(&self) {
        let old = self.store.old_keys().unwrap_or_default();
        if old.is_empty() {
            return;
        }
        let keys = self.engine.keys();
        let moved = old.iter().all(|old| keys.has(old.provider) || keys.set(old.provider, &old.key).is_ok());
        if moved {
            if let Err(e) = self.store.forget_old_keys() {
                log::error!("old keys are still in the database: {e}");
            }
            self.changed(Changed::Providers);
        } else {
            log::warn!("the keychain did not take the old keys; Talx tries again at the next start");
        }
    }
}

/// Everything that must happen now and then but keeps nobody waiting.
fn chores(talx: &Weak<Talx>, started: SystemTime) {
    if let Some(talx) = talx.upgrade() {
        // Other apps may still be silent after a crash.
        talx.world.mute_others(false);
        talx.move_old_keys();
        talx.forget_cancelled(started);
        talx.remove_orphans(started);
    }
    while let Some(talx) = talx.upgrade() {
        talx.sweep();
        drop(talx);
        std::thread::sleep(Duration::from_secs(60 * 60));
    }
}

fn is_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn remove(path: &Path) {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => log::warn!("could not delete a recording: {e}"),
        _ => {}
    }
}

fn shortcut_taken() -> Problem {
    problem(ProblemKind::Unknown, "Another app already uses this shortcut. Choose a different one.")
}

/// The label of the main window, as in `capabilities/`.
pub const MAIN_WINDOW: &str = "main";

pub const PLATFORM: Platform = if cfg!(target_os = "macos") {
    Platform::Macos
} else if cfg!(windows) {
    Platform::Windows
} else {
    Platform::Linux
};

#[cfg(test)]
mod tests {
    use super::is_id;

    #[test]
    fn an_id_cannot_lead_out_of_the_audio_folder() {
        assert!(is_id("7b0c1c0e-2f5a-4c0e-9d0c-1a2b3c4d5e6f"));
        for bad in ["", "..", "../talx", "a/b", "a\\b", "a.b", "C:"] {
            assert!(!is_id(bad), "{bad}");
        }
    }
}
