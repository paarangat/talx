//! Everything a session needs from outside, as one trait: microphone, engine, clipboard, sounds
//! and windows. The app uses [`super::live::LiveWorld`]; tests use a scripted one.

use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use talx_core::prompt::Prompt;
use talx_core::*;
use talx_engine::audio::{Captured, Recording};
use talx_engine::listen::Heard;
use talx_engine::sounds::Sound;
use talx_engine::{Request, Transcript};
use talx_platform::{Insert, Inserted};

pub type Work<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type Samples = Arc<Vec<f32>>;

/// An open microphone.
pub trait Mic: Send {
    fn set_paused(&self, paused: bool);
    /// Blocks for the last syllable.
    fn stop(self: Box<Self>) -> Recording;
}

/// Turns sound into words while it arrives.
pub trait Ear: Send {
    fn push(&self, samples: Samples);
    fn finish(self: Box<Self>) -> Work<'static, Result<Transcript, Problem>>;
    fn cancel(self: Box<Self>);
}

pub trait World: Send + Sync + 'static {
    fn settings(&self) -> Arc<Settings>;

    fn frontmost_app(&self) -> Option<AppRef>;
    /// Somebody works in Talx's own window, so there is no app to write into.
    fn talx_in_front(&self) -> bool;
    fn selected_text(&self) -> Option<String>;
    fn clipboard(&self) -> Option<String>;
    fn insert(&self, request: &Insert) -> Inserted;
    fn undo_insert(&self) -> bool;
    fn mute_others(&self, mute: bool);
    fn play(&self, sound: Sound, volume: f32);

    /// Loads the voice model ahead of time.
    fn warm(&self, speech: &SpeechSettings);
    fn record(
        &self,
        capture: &CaptureSettings,
        path: Option<&Path>,
        on: Box<dyn Fn(Captured) + Send + Sync>,
    ) -> Result<Box<dyn Mic>, Problem>;
    fn listen(&self, request: Request, on: Box<dyn Fn(Heard) + Send + Sync>) -> Box<dyn Ear>;
    fn read_audio(&self, path: &Path) -> Result<Vec<f32>, Problem>;
    fn transcribe<'a>(
        &'a self,
        samples: Samples,
        request: &'a Request,
        progress: Box<dyn Fn(f32) + Send + Sync + 'a>,
    ) -> Work<'a, Result<Transcript, Problem>>;
    fn write<'a>(
        &'a self,
        writing: &'a WritingSettings,
        prompt: &'a Prompt,
    ) -> Work<'a, Result<String, Problem>>;

    /// `moved` is false when only the live words changed, which windows and tray need not know.
    fn show(&self, state: &SessionState, moved: bool);
    fn level(&self, level: u8);
    fn changed(&self, what: Changed);
    /// A note was written: keep its Markdown file up to date.
    fn note_written(&self, note: &Note);
}
