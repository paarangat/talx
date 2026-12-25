//! Opening a microphone, and keeping it open for a moment in case it is needed again.

use super::devices::{choose, microphones};
use super::priority;
use super::session::Event;
use crate::{problem, Result};
use handy_recorder::{AudioChunk, Error, ErrorKind, Permission, Recorder, RecorderConfig, Sink};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use talx_core::{CaptureSettings, Problem, ProblemKind};

/// Opening takes up to a second, longer for headsets. Within this time the next recording starts
/// at once.
const KEEP_WARM: Duration = Duration::from_secs(30);

pub(super) fn check_permission() -> Result<()> {
    match handy_recorder::permission_status() {
        Permission::Denied => Err(explain(ErrorKind::PermissionDenied, "")),
        _ => Ok(()),
    }
}

/// Closes the microphone that is only open in case it is needed again.
pub(super) fn forget_warm() {
    WARM.take_if(|_| false);
}

/// What went wrong, for people.
pub(super) fn explain(kind: ErrorKind, name: &str) -> Problem {
    let name = if name.is_empty() { "The microphone" } else { name };
    match kind {
        ErrorKind::PermissionDenied => problem(
            ProblemKind::MicrophoneDenied,
            "Talx is not allowed to use the microphone. Allow it in the privacy settings of your computer.",
        ),
        ErrorKind::DeviceUnavailable => problem(
            ProblemKind::MicrophoneMissing,
            "No microphone found. Plug one in, or pick another one in the settings.",
        ),
        ErrorKind::DeviceBusy => problem(
            ProblemKind::MicrophoneMissing,
            format!("{name} is being used by another app. Close that app, or pick another microphone."),
        ),
        ErrorKind::DeviceLost => problem(
            ProblemKind::MicrophoneMissing,
            format!("{name} was disconnected. What you said until then is safe."),
        ),
        ErrorKind::NoAudio | ErrorKind::OpenTimedOut => problem(
            ProblemKind::MicrophoneSilent,
            format!("{name} does not answer. Unplug it and plug it in again, or pick another one."),
        ),
        _ => problem(
            ProblemKind::MicrophoneMissing,
            format!("{name} stopped working. What you said until then is safe."),
        ),
    }
}

/// Passes sound on to the recording's thread. An unbounded channel never makes it wait.
pub(super) struct Forward {
    events: Sender<Event>,
    first: bool,
}

impl Sink for Forward {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        // The recorder's own thread can only be reached from here.
        if std::mem::take(&mut self.first) {
            priority::go_first();
        }
        // Only fails when the recording is already over.
        let _ = self.events.send(Event::Chunk(chunk.samples[..chunk.valid_frames].to_vec()));
    }
}

pub(super) type OnFailure = Box<dyn FnOnce(Error) + Send>;
type Open = dyn Fn(OnFailure) -> std::result::Result<(Recorder<Forward>, String), Error> + Send + Sync;

/// Where a recording's sound comes from.
#[derive(Clone)]
pub(super) struct Source {
    wanted: Wanted,
    open: Arc<Open>,
    warm: Arc<Warm>,
}

/// The settings that led to a microphone. The same settings get the same one back.
#[derive(Clone, PartialEq, Eq)]
struct Wanted {
    microphone: Option<String>,
    avoid_bluetooth: bool,
}

impl Source {
    pub fn system(capture: &CaptureSettings) -> Self {
        let wanted =
            Wanted { microphone: capture.microphone.clone(), avoid_bluetooth: capture.avoid_bluetooth };
        let capture = capture.clone();
        let open = move |on_failure: OnFailure| {
            let all = microphones();
            let chosen = choose(&capture, &all);
            // Without a list, the system's default is still worth a try.
            let config =
                RecorderConfig { device: chosen.map(|mic| mic.id.clone()), ..RecorderConfig::speech() };
            let recorder = Recorder::open_with_failure_handler(config, on_failure)?;
            let name = chosen.map_or_else(|| recorder.info().device.name.clone(), |mic| mic.name.clone());
            Ok((recorder, name))
        };
        Self { wanted, open: Arc::new(open), warm: WARM.clone() }
    }

    #[cfg(test)]
    pub fn fake(mic: handy_recorder::testing::FakeMic, keep_warm: Duration) -> Self {
        let open = move |on_failure: OnFailure| {
            let recorder = mic.open(RecorderConfig::speech(), Some(on_failure), Duration::from_secs(2))?;
            Ok((recorder, "Fake".to_string()))
        };
        Self {
            wanted: Wanted { microphone: None, avoid_bluetooth: false },
            open: Arc::new(open),
            warm: Arc::new(Warm::new(keep_warm)),
        }
    }

    pub fn take_warm(&self) -> Option<Mic> {
        self.warm.take_if(|mic| mic.wanted == self.wanted && !mic.failed())
    }

    /// May take a second or more.
    pub fn open(&self) -> std::result::Result<Mic, Error> {
        let state = Arc::new(State::default());
        let handler = state.clone();
        let on_failure = Box::new(move |error: Error| {
            handler.failed.store(true, Ordering::Release);
            if let Some(events) = handler.events.lock().as_ref() {
                let _ = events.send(Event::Failed(error));
            }
        });
        let (recorder, name) = (self.open)(on_failure)?;
        Ok(Mic { recorder, name, wanted: self.wanted.clone(), state })
    }

    pub fn keep_warm(&self, mic: Mic) {
        self.warm.keep(mic);
    }
}

/// An open microphone.
pub(super) struct Mic {
    recorder: Recorder<Forward>,
    pub name: String,
    wanted: Wanted,
    state: Arc<State>,
}

/// Shared with the handler that hears about failures.
#[derive(Default)]
struct State {
    failed: AtomicBool,
    events: Mutex<Option<Sender<Event>>>,
}

impl Mic {
    pub fn start(&self, events: Sender<Event>) -> std::result::Result<(), Error> {
        *self.state.events.lock() = Some(events.clone());
        self.recorder.start(Forward { events, first: true }).map_err(|refused| refused.error)
    }

    /// Everything heard so far has been delivered when this returns. Tells how many milliseconds
    /// of sound got lost because the computer had no time for them.
    pub fn stop(&self) -> u32 {
        let stopped = self.recorder.stop();
        *self.state.events.lock() = None;
        match stopped {
            Ok(stopped) => {
                let rate = u64::from(self.recorder.info().device_format.sample_rate.max(1));
                (stopped.dropped_frames * 1000 / rate) as u32
            }
            Err(error) => {
                log::warn!("the microphone did not stop cleanly: {:?}", error.kind());
                self.state.failed.store(true, Ordering::Release);
                0
            }
        }
    }

    pub fn failed(&self) -> bool {
        self.state.failed.load(Ordering::Acquire)
    }
}

static WARM: LazyLock<Arc<Warm>> = LazyLock::new(|| Arc::new(Warm::new(KEEP_WARM)));

/// Holds at most one open microphone that nobody uses right now.
struct Warm {
    keep_for: Duration,
    /// The number tells a microphone from the one that was here before it.
    slot: Mutex<(u64, Option<Mic>)>,
}

impl Warm {
    fn new(keep_for: Duration) -> Self {
        Self { keep_for, slot: Mutex::new((0, None)) }
    }

    /// Empties the slot. The microphone comes back if it `fits`, and is closed if not.
    fn take_if(&self, fits: impl FnOnce(&Mic) -> bool) -> Option<Mic> {
        let mic = self.slot.lock().1.take()?;
        if fits(&mic) {
            return Some(mic);
        }
        close(mic);
        None
    }

    fn keep(self: &Arc<Self>, mic: Mic) {
        let (number, replaced) = {
            let mut slot = self.slot.lock();
            slot.0 += 1;
            (slot.0, slot.1.replace(mic))
        };
        if let Some(replaced) = replaced {
            close(replaced);
        }
        let warm = self.clone();
        in_background(move || {
            std::thread::sleep(warm.keep_for);
            let mut slot = warm.slot.lock();
            let expired = if slot.0 == number { slot.1.take() } else { None };
            drop(slot);
            drop(expired);
        });
    }
}

/// Closing waits for the driver, so it happens elsewhere.
pub(super) fn close(mic: Mic) {
    in_background(move || drop(mic));
}

pub(super) fn in_background(work: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name("talx-mic".into()).spawn(work) {
        log::warn!("cannot start a thread for the microphone: {error}");
    }
}
