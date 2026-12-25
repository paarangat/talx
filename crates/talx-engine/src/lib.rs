//! Everything that listens or writes: audio capture, speech models, cloud providers.

pub mod audio;
pub mod cloud;
mod http;
pub mod keys;
pub mod listen;
pub mod local;
pub mod providers;
pub mod sounds;
pub mod vad;
pub mod writer;

use std::path::PathBuf;
use std::sync::Arc;
use talx_core::*;

/// Sound inside Talx is always 16 kHz, mono, f32.
pub const RATE: u32 = 16_000;

pub type Result<T> = std::result::Result<T, Problem>;

/// Shorthand for a [`Problem`] without an action label.
pub fn problem(kind: ProblemKind, message: impl Into<String>) -> Problem {
    Problem { kind, message: message.into(), action: None }
}

#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// `<app data>`; models go to `models/` below it.
    pub data_dir: PathBuf,
    /// Folder with the bundled voice-activity model (`silero-vad.gguf`) and sounds.
    pub resource_dir: PathBuf,
    /// This binary. The local engine runs as `<worker_exe> --engine-worker`, so a crash in a
    /// speech model never takes the app down and its memory goes back when it is idle.
    pub worker_exe: PathBuf,
}

/// What a recording needs to become words.
#[derive(Clone, Debug)]
pub struct Request {
    pub speech: SpeechSettings,
    /// Dictionary words the engine should expect.
    pub vocabulary: Vec<String>,
    /// Emit [`listen::Heard::Piece`] at every pause of this length (keep-listening mode).
    pub piece_after_ms: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transcript {
    /// Empty when nobody spoke. Never invented.
    pub text: String,
    pub language: Option<String>,
    /// "Parakeet v3", "Groq Whisper".
    pub engine: String,
}

/// One per app. Cheap to clone.
#[derive(Clone)]
pub struct Engine {
    pub(crate) inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub keys: keys::Keys,
    pub local: local::Local,
    pub vad: vad::Vad,
}

impl Engine {
    /// `on_model` is called whenever a model's state or download progress changes (at most ten
    /// times a second). Must be called inside a tokio runtime.
    pub fn new(config: EngineConfig, on_model: impl Fn(LocalModel) + Send + Sync + 'static) -> Self {
        let local = local::Local::new(&config, Arc::new(on_model));
        let keys = keys::Keys::new(&config.data_dir);
        let vad = vad::Vad::new(&config.resource_dir);
        Self { inner: Arc::new(Inner { keys, local, vad }) }
    }

    pub fn keys(&self) -> &keys::Keys {
        &self.inner.keys
    }

    pub fn local(&self) -> &local::Local {
        &self.inner.local
    }

    /// Loads the chosen local model ahead of time. Called when the shortcut goes down.
    pub fn warm(&self, speech: &SpeechSettings) {
        if speech.place == Place::Device {
            self.inner.local.warm(&speech.local_model);
        }
    }

    /// Does the slow part of the first dictation before anybody talks: macOS builds a model for
    /// the graphics card when it first runs, and that can keep the computer too busy to record.
    /// Called when Talx starts and when there is another model. Elsewhere no graphics card is used.
    pub fn rehearse(&self, speech: &SpeechSettings) {
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) && speech.place == Place::Device {
            self.inner.local.rehearse(&speech.local_model);
        }
    }

    /// Starts turning a live recording into words. Never blocks and never fails: problems come
    /// out of [`listen::Listener::finish`].
    pub fn listen(
        &self,
        request: Request,
        on_heard: impl Fn(listen::Heard) + Send + Sync + 'static,
    ) -> listen::Listener {
        listen::Listener::start(self.clone(), request, Arc::new(on_heard))
    }

    /// Words for a finished recording: retry, crash recovery, imported files.
    /// `progress` goes from 0.0 to 1.0.
    pub async fn transcribe(
        &self,
        samples: Arc<Vec<f32>>,
        request: &Request,
        progress: impl Fn(f32) + Send + Sync,
    ) -> Result<Transcript> {
        listen::transcribe(self, samples, request, &progress).await
    }

    /// Asks the writing model. Returns `WritingModelMissing` when none is set up.
    pub async fn write(&self, writing: &WritingSettings, prompt: &prompt::Prompt) -> Result<String> {
        writer::write(self, writing, prompt).await
    }

    /// All providers, with which have keys and which local servers answer (200 ms limit).
    pub async fn providers(&self, writing: &WritingSettings) -> Vec<Provider> {
        providers::list(self, writing).await
    }

    /// Checks a key (or a local server when `key` is `None`) against the provider, and lists its
    /// writing models.
    pub async fn check(&self, provider: ProviderId, key: Option<&str>, base_url: &str) -> KeyCheck {
        providers::check(self, provider, key, base_url).await
    }
}

/// Call first thing in `main`. Returns only when this process is not an engine worker.
pub fn run_worker_if_asked() {
    if std::env::args().nth(1).as_deref() == Some(local::WORKER_FLAG) {
        local::worker_main();
        std::process::exit(0);
    }
}
