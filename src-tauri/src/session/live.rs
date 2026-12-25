//! The real outside: this computer.

use super::world::{Ear, Mic, Samples, Work, World};
use crate::app::{SharedMeter, SharedSettings, MAIN_WINDOW};
use crate::{hotkeys, notes, tray, windows};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use talx_core::prompt::Prompt;
use talx_core::*;
use talx_engine::audio::{read_file, Captured, Recorder, Recording};
use talx_engine::listen::{Heard, Listener};
use talx_engine::sounds::{self, Sound};
use talx_engine::{Engine, Request, Transcript};
use talx_platform::{Insert, Inserted};
use tauri::{AppHandle, Emitter, Manager};

pub struct LiveWorld {
    pub app: AppHandle,
    pub engine: Engine,
    pub settings: SharedSettings,
    pub data_dir: PathBuf,
    /// The microphone test, which has to let go before a recording begins.
    pub meter: SharedMeter,
}

impl Mic for Recorder {
    fn set_paused(&self, paused: bool) {
        Recorder::set_paused(self, paused);
    }
    fn stop(self: Box<Self>) -> Recording {
        Recorder::stop(*self)
    }
}

impl Ear for Listener {
    fn push(&self, samples: Samples) {
        Listener::push(self, samples);
    }
    fn finish(self: Box<Self>) -> Work<'static, Result<Transcript, Problem>> {
        Box::pin(Listener::finish(*self))
    }
    fn cancel(self: Box<Self>) {
        Listener::cancel(*self);
    }
}

impl World for LiveWorld {
    fn settings(&self) -> Arc<Settings> {
        self.settings.read().clone()
    }

    fn frontmost_app(&self) -> Option<AppRef> {
        talx_platform::frontmost_app()
    }
    fn talx_in_front(&self) -> bool {
        self.app.get_webview_window(MAIN_WINDOW).is_some_and(|w| w.is_focused().unwrap_or(false))
    }
    fn selected_text(&self) -> Option<String> {
        talx_platform::selected_text()
    }
    fn clipboard(&self) -> Option<String> {
        talx_platform::clipboard_text()
    }
    fn insert(&self, request: &Insert) -> Inserted {
        talx_platform::insert(request)
    }
    fn undo_insert(&self) -> bool {
        talx_platform::undo_insert()
    }
    fn mute_others(&self, mute: bool) {
        talx_platform::mute_others(mute, &self.data_dir);
    }
    fn play(&self, sound: Sound, volume: f32) {
        sounds::play(sound, volume);
    }

    fn warm(&self, speech: &SpeechSettings) {
        self.engine.warm(speech);
    }
    fn record(
        &self,
        capture: &CaptureSettings,
        path: Option<&Path>,
        on: Box<dyn Fn(Captured) + Send + Sync>,
    ) -> Result<Box<dyn Mic>, Problem> {
        self.meter.lock().take();
        Ok(Box::new(Recorder::start(capture, path, on)?))
    }
    fn listen(&self, request: Request, on: Box<dyn Fn(Heard) + Send + Sync>) -> Box<dyn Ear> {
        Box::new(self.engine.listen(request, on))
    }
    fn read_audio(&self, path: &Path) -> Result<Vec<f32>, Problem> {
        read_file(path)
    }
    fn transcribe<'a>(
        &'a self,
        samples: Samples,
        request: &'a Request,
        progress: Box<dyn Fn(f32) + Send + Sync + 'a>,
    ) -> Work<'a, Result<Transcript, Problem>> {
        Box::pin(self.engine.transcribe(samples, request, progress))
    }
    fn write<'a>(
        &'a self,
        writing: &'a WritingSettings,
        prompt: &'a Prompt,
    ) -> Work<'a, Result<String, Problem>> {
        Box::pin(self.engine.write(writing, prompt))
    }

    fn show(&self, state: &SessionState, moved: bool) {
        let _ = self.app.emit("session", state);
        if moved {
            hotkeys::recording(&self.app, crate::records(state.phase));
            windows::session_changed(&self.app, state, &self.settings());
            tray::session_changed(&self.app, state);
        }
    }
    fn level(&self, level: u8) {
        let _ = self.app.emit("level", level);
    }
    fn changed(&self, what: Changed) {
        let _ = self.app.emit("changed", what);
    }
    fn note_written(&self, note: &Note) {
        notes::keep_file(&self.settings(), note);
    }
}
