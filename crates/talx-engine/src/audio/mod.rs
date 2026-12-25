//! Capture, recording to disk, and reading sound files.

mod devices;
mod file;
mod level;
mod mic;
mod priority;
mod resample;
mod session;
mod spool;
#[cfg(target_os = "macos")]
mod transport_macos;

pub use devices::{microphones, watch_microphones};
pub use file::read_file;
pub use level::levels_of;
pub use spool::write_wav;

use crate::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use talx_core::{CaptureSettings, Problem};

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
    /// The recording goes on in memory but cannot be written to disk right now.
    NotSaved(Problem),
    /// The microphone went away. What was said so far is safe; call [`Recorder::stop`].
    Lost(Problem),
}

/// What a finished recording left behind.
#[derive(Clone, Debug)]
pub struct Recording {
    /// 16-bit WAV, written while recording, valid even if the process is killed.
    /// `None` when no path was given or the whole recording could not be saved.
    pub path: Option<PathBuf>,
    pub duration_ms: u32,
    /// Sound that got lost because the computer was too busy to take it.
    pub missing_ms: u32,
    pub levels: Vec<u8>,
    pub samples: Arc<Vec<f32>>,
}

pub struct Recorder {
    session: session::Handle,
}

impl Recorder {
    /// Opens the microphone (or reuses the one kept warm for 30 seconds) and returns at once.
    /// Everything after that comes through `on`. `path` is where to spool; `None` keeps the
    /// recording in memory only (private mode, practice).
    pub fn start(
        capture: &CaptureSettings,
        path: Option<&Path>,
        on: impl Fn(Captured) + Send + Sync + 'static,
    ) -> Result<Self> {
        mic::check_permission()?;
        let session =
            session::start(mic::Source::system(capture), session::Keep::Everything, path, Arc::new(on))?;
        Ok(Self { session })
    }

    pub fn set_paused(&self, paused: bool) {
        self.session.set_paused(paused);
    }

    /// Keeps recording for 200 ms so the last syllable is not cut, then stops.
    pub fn stop(self) -> Recording {
        self.session.stop()
    }
}

/// Only drives the level meter in settings and onboarding. Stops when dropped.
pub struct Meter {
    _session: session::Handle,
}

impl Meter {
    pub fn start(capture: &CaptureSettings, on: impl Fn(Captured) + Send + Sync + 'static) -> Result<Self> {
        mic::check_permission()?;
        let session =
            session::start(mic::Source::system(capture), session::Keep::Nothing, None, Arc::new(on))?;
        Ok(Self { _session: session })
    }
}
