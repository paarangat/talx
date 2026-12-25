//! Capture, recording to disk, and reading sound files.

use crate::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use talx_core::{CaptureSettings, Microphone, Problem};

pub fn microphones() -> Vec<Microphone> {
    todo!()
}

/// Calls back when a microphone appears, disappears or the default changes.
pub fn watch_microphones(_on_change: impl Fn() + Send + 'static) {
    todo!()
}

#[derive(Clone)]
pub enum Captured {
    /// The first real sound arrived: only now is it true to say "listening".
    Started { microphone: String },
    /// 0 to 255, perceptual, 20 a second.
    Level(u8),
    /// 16 kHz mono, in order, no gaps.
    Samples(Arc<Vec<f32>>),
    /// Nothing but digital zeros for two seconds.
    Silent { microphone: String },
    /// The microphone went away. What was said so far is safe; call [`Recorder::stop`].
    Lost(Problem),
}

/// What a finished recording left behind.
#[derive(Clone, Debug)]
pub struct Recording {
    /// 16-bit WAV, written while recording, valid even if the process is killed.
    pub path: Option<PathBuf>,
    pub duration_ms: u32,
    pub levels: Vec<u8>,
    pub samples: Arc<Vec<f32>>,
}

pub struct Recorder {
    _p: (),
}

impl Recorder {
    /// Opens the microphone (or reuses the one kept warm for 30 seconds) and returns at once.
    /// Everything after that comes through `on`. `path` is where to spool; `None` keeps the
    /// recording in memory only (private mode, practice).
    pub fn start(_capture: &CaptureSettings, _path: Option<&Path>, _on: impl Fn(Captured) + Send + Sync + 'static) -> Result<Self> {
        todo!()
    }
    pub fn set_paused(&self, _paused: bool) {
        todo!()
    }
    /// Keeps recording for 200 ms so the last syllable is not cut, then stops.
    pub fn stop(self) -> Recording {
        todo!()
    }
}

/// Only drives the level meter in settings and onboarding. Stops when dropped.
pub struct Meter {
    _p: (),
}

impl Meter {
    pub fn start(_capture: &CaptureSettings, _on: impl Fn(Captured) + Send + Sync + 'static) -> Result<Self> {
        todo!()
    }
}

/// wav, mp3, m4a/aac, flac, ogg/opus, and the sound of mp4/mov where the codec allows it.
pub fn read_file(_path: &Path) -> Result<Vec<f32>> {
    todo!()
}

pub fn write_wav(_path: &Path, _samples: &[f32]) -> std::io::Result<()> {
    todo!()
}

/// One byte per 50 ms.
pub fn levels_of(_samples: &[f32]) -> Vec<u8> {
    todo!()
}
