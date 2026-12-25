//! One recording, from opening the microphone to the finished file.

use super::level::Levels;
use super::mic::{close, explain, in_background, Mic, Source};
use super::spool::Spool;
use super::{Captured, Recording};
use crate::{problem, Result, RATE};
use handy_recorder::{Error, ErrorKind};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use talx_core::ProblemKind;

/// People let go of the key while the last syllable is still in the air.
const TAIL: Duration = Duration::from_millis(200);
/// Real rooms are never perfectly silent. This long a run of zeros means a switched-off
/// microphone.
const SILENT_AFTER: usize = 2 * RATE as usize;

pub(super) enum Event {
    Opened(Box<Mic>),
    Chunk(Vec<f32>),
    Failed(Error),
    Pause(bool),
    Stop,
    Abandon,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Keep {
    Everything,
    /// Only levels: the meter in the settings.
    Nothing,
}

type On = Arc<dyn Fn(Captured) + Send + Sync>;

/// Stops the recording when dropped.
pub(super) struct Handle {
    events: Sender<Event>,
    thread: Option<JoinHandle<Recording>>,
}

impl Handle {
    pub fn set_paused(&self, paused: bool) {
        let _ = self.events.send(Event::Pause(paused));
    }

    pub fn stop(mut self) -> Recording {
        let _ = self.events.send(Event::Stop);
        let recording = self.thread.take().and_then(|thread| thread.join().ok());
        recording.unwrap_or_else(|| Recording {
            path: None,
            duration_ms: 0,
            missing_ms: 0,
            levels: Vec::new(),
            samples: Arc::default(),
        })
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Abandon);
    }
}

pub(super) fn start(source: Source, keep: Keep, path: Option<&Path>, on: On) -> Result<Handle> {
    let cannot_start = |error| {
        log::error!("cannot start recording: {error}");
        problem(ProblemKind::Unknown, "Talx could not start recording. Close some apps and try again.")
    };
    let trouble = on.clone();
    let spool = path.map(|path| {
        Spool::start(path, move |error| {
            let message = match error.kind() {
                std::io::ErrorKind::StorageFull => {
                    "Your disk is full. Talx keeps recording, but free some space before you stop."
                }
                _ => "Talx cannot save this recording to your disk. It keeps recording and tries again.",
            };
            trouble(Captured::NotSaved(problem(ProblemKind::StorageFull, message)));
        })
    });
    let spool = spool.transpose().map_err(cannot_start)?;

    let (events, incoming) = channel();
    let mut session = Session {
        source,
        events: events.clone(),
        on,
        keep,
        spool,
        mic: None,
        name: String::new(),
        started: false,
        paused: false,
        lost: false,
        retried: false,
        zeros: 0,
        meter: Levels::default(),
        levels: Vec::new(),
        samples: Vec::new(),
    };
    // A warm microphone starts here and now, not when the thread gets its turn.
    match session.source.take_warm() {
        Some(mic) => session.attach(mic),
        None => session.open(None),
    }
    let thread = std::thread::Builder::new()
        .name("talx-recording".into())
        .spawn(move || session.run(&incoming))
        .map_err(cannot_start)?;
    Ok(Handle { events, thread: Some(thread) })
}

struct Session {
    source: Source,
    events: Sender<Event>,
    on: On,
    keep: Keep,
    spool: Option<Spool>,
    mic: Option<Mic>,
    name: String,
    started: bool,
    paused: bool,
    lost: bool,
    /// Whether the microphone was already opened again since it last gave sound.
    retried: bool,
    zeros: usize,
    meter: Levels,
    levels: Vec<u8>,
    samples: Vec<f32>,
}

impl Session {
    fn run(mut self, incoming: &Receiver<Event>) -> Recording {
        // The channel cannot close: `self` holds a sender.
        while let Ok(event) = incoming.recv() {
            match event {
                Event::Opened(mic) => self.attach(*mic),
                Event::Failed(error) => self.failed(&error),
                Event::Chunk(chunk) => self.hear(chunk),
                Event::Pause(paused) => self.paused = paused,
                Event::Stop => {
                    self.hear_the_tail(incoming);
                    break;
                }
                Event::Abandon => break,
            }
        }
        self.finish(incoming)
    }

    /// Opening can take seconds, and somebody may stop before it is done.
    fn open(&self, replaced: Option<Mic>) {
        let source = self.source.clone();
        let events = self.events.clone();
        in_background(move || {
            // Some drivers only open a microphone again after it was closed.
            drop(replaced);
            let opened = source.open().map_or_else(Event::Failed, |mic| Event::Opened(Box::new(mic)));
            if let Err(unwanted) = events.send(opened) {
                if let Event::Opened(mic) = unwanted.0 {
                    source.keep_warm(*mic);
                }
            }
        });
    }

    fn attach(&mut self, mic: Mic) {
        self.name = mic.name.clone();
        let started = mic.start(self.events.clone());
        self.mic = Some(mic);
        if let Err(error) = started {
            self.failed(&error);
        }
    }

    fn failed(&mut self, error: &Error) {
        log::warn!("microphone: {:?}", error.kind());
        let mic = self.mic.take();
        let hopeless = matches!(
            error.kind(),
            ErrorKind::DeviceLost | ErrorKind::PermissionDenied | ErrorKind::DeviceBusy
        );
        if !hopeless && !self.retried {
            // For example a changed sample rate or a restarted sound server.
            self.retried = true;
            self.open(mic);
            return;
        }
        if let Some(mic) = mic {
            close(mic);
        }
        if !self.lost {
            self.lost = true;
            self.tell(Captured::Lost(explain(error.kind(), &self.name)));
        }
    }

    fn hear(&mut self, chunk: Vec<f32>) {
        if self.paused {
            return;
        }
        if chunk.iter().all(|&sample| sample == 0.0) {
            let before = self.zeros;
            self.zeros += chunk.len();
            if before < SILENT_AFTER && self.zeros >= SILENT_AFTER {
                self.tell(Captured::Silent { microphone: self.name.clone() });
            }
            if !self.started {
                return;
            }
        } else {
            self.zeros = 0;
            self.retried = false;
            if !self.started {
                self.started = true;
                self.tell(Captured::Started { microphone: self.name.clone() });
            }
        }

        let mut levels = Vec::new();
        self.meter.push(&chunk, |level| levels.push(level));
        for &level in &levels {
            self.tell(Captured::Level(level));
        }
        if self.keep == Keep::Everything {
            self.levels.extend(levels);
            self.samples.extend(&chunk);
            let chunk = Arc::new(chunk);
            if let Some(spool) = &self.spool {
                spool.write(chunk.clone());
            }
            self.tell(Captured::Samples(chunk));
        }
    }

    fn hear_the_tail(&mut self, incoming: &Receiver<Event>) {
        let until = Instant::now() + TAIL;
        while self.mic.is_some() && !self.paused {
            let left = until.saturating_duration_since(Instant::now());
            match incoming.recv_timeout(left) {
                Ok(Event::Chunk(chunk)) => self.hear(chunk),
                Ok(Event::Failed(_)) | Err(_) => break,
                Ok(_) => {}
            }
        }
    }

    fn finish(mut self, incoming: &Receiver<Event>) -> Recording {
        let mut missing_ms = 0;
        if let Some(mic) = self.mic.take() {
            missing_ms = mic.stop();
            if mic.failed() {
                close(mic);
            } else {
                self.source.keep_warm(mic);
            }
        }
        while let Ok(event) = incoming.try_recv() {
            match event {
                Event::Chunk(chunk) => self.hear(chunk),
                Event::Opened(mic) => self.source.keep_warm(*mic),
                _ => {}
            }
        }
        Recording {
            path: self.spool.take().and_then(Spool::finish),
            duration_ms: (self.samples.len() as u64 * 1000 / u64::from(RATE)) as u32,
            missing_ms,
            levels: self.levels,
            samples: Arc::new(self.samples),
        }
    }

    /// Whatever the listener does, the recording goes on.
    fn tell(&self, what: Captured) {
        if catch_unwind(AssertUnwindSafe(|| (self.on)(what))).is_err() {
            log::error!("a listener of the recording failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use handy_recorder::testing::{FakeError, FakeMic};
    use parking_lot::Mutex;
    use std::sync::mpsc::RecvTimeoutError;

    /// Runs a recording on a 48 kHz stereo microphone and notes what it reports.
    struct Fixture {
        mic: FakeMic,
        source: Source,
        seen: Arc<Mutex<Vec<String>>>,
    }

    impl Fixture {
        fn new(keep_warm: Duration) -> Self {
            let mic = FakeMic::new(48_000, 2);
            Self { source: Source::fake(mic.clone(), keep_warm), mic, seen: Arc::default() }
        }

        fn start(&self, path: Option<&Path>) -> Handle {
            let seen = self.seen.clone();
            let on = move |captured: Captured| {
                seen.lock().push(match captured {
                    Captured::Started { microphone } => format!("started {microphone}"),
                    Captured::Silent { .. } => "silent".into(),
                    Captured::Lost(problem) => format!("lost: {}", problem.message),
                    Captured::NotSaved(_) => "not saved".into(),
                    Captured::Level(_) => return,
                    Captured::Samples(_) => return,
                });
            };
            let handle = start(self.source.clone(), Keep::Everything, path, Arc::new(on)).unwrap();
            self.wait(|| self.mic.is_streaming());
            // The stream runs a moment before the recording is attached to it.
            std::thread::sleep(Duration::from_millis(100));
            handle
        }

        fn wait(&self, done: impl Fn() -> bool) {
            let until = Instant::now() + Duration::from_secs(5);
            while !done() {
                assert!(Instant::now() < until, "waited too long; saw {:?}", self.seen.lock());
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        fn saw(&self, what: &str) -> bool {
            self.seen.lock().iter().any(|seen| seen.starts_with(what))
        }

        fn play(&self, seconds: f32, volume: f32) {
            for part in 0..(seconds * 100.0) as usize {
                let sound: Vec<f32> =
                    (0..960).map(|i| volume * ((part * 480 + i / 2) as f32 * 0.05).sin().max(0.01)).collect();
                assert!(self.mic.push(&sound));
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    #[test]
    fn starts_with_the_first_real_sound_and_keeps_all_of_it() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.wav");
        let fixture = Fixture::new(Duration::ZERO);
        let recording = fixture.start(Some(&path));
        fixture.play(0.5, 0.0);
        std::thread::sleep(Duration::from_millis(50));
        assert!(!fixture.saw("started"), "zeros are not listening");
        fixture.play(1.0, 0.3);
        let recording = recording.stop();
        assert!(fixture.saw("started Fake"));
        assert!(recording.duration_ms.abs_diff(1000) <= 60, "{}", recording.duration_ms);
        assert_eq!(recording.missing_ms, 0);
        assert_eq!(recording.levels.len(), recording.samples.len() / 800);
        assert_eq!(crate::audio::read_file(&recording.path.unwrap()).unwrap().len(), recording.samples.len());
    }

    #[test]
    fn sound_that_got_lost_is_admitted() {
        let fixture = Fixture::new(Duration::ZERO);
        let recording = fixture.start(None);
        // Five seconds at once are more than the recorder can hold on to.
        assert!(fixture.mic.push(&[0.3; 5 * 960 * 100]));
        fixture.play(0.3, 0.3);
        assert!(recording.stop().missing_ms > 1000);
    }

    #[test]
    fn pausing_leaves_the_pause_out() {
        let fixture = Fixture::new(Duration::ZERO);
        let recording = fixture.start(None);
        fixture.play(0.5, 0.3);
        std::thread::sleep(Duration::from_millis(100));
        recording.set_paused(true);
        fixture.play(0.5, 0.3);
        std::thread::sleep(Duration::from_millis(100));
        recording.set_paused(false);
        fixture.play(0.5, 0.3);
        assert!(recording.stop().duration_ms.abs_diff(1000) <= 80);
    }

    #[test]
    fn a_muted_microphone_and_a_pulled_plug_are_reported() {
        let fixture = Fixture::new(Duration::ZERO);
        let recording = fixture.start(None);
        fixture.play(0.5, 0.3);
        fixture.play(2.2, 0.0);
        fixture.wait(|| fixture.saw("silent"));
        fixture.play(0.5, 0.3);
        std::thread::sleep(Duration::from_millis(50));
        fixture.mic.report_error(FakeError::DeviceNotAvailable);
        fixture.wait(|| fixture.saw("lost: Fake was disconnected"));
        assert!(recording.stop().duration_ms > 3000, "what was said before is safe");
    }

    #[test]
    fn a_hiccup_of_the_sound_system_does_not_end_the_recording() {
        let fixture = Fixture::new(Duration::ZERO);
        let recording = fixture.start(None);
        fixture.play(0.5, 0.3);
        std::thread::sleep(Duration::from_millis(50));
        // Held closed, or the gap would be too short to be seen.
        let closed = fixture.mic.hang_next_start();
        fixture.mic.report_error(FakeError::Other);
        fixture.wait(|| !fixture.mic.is_streaming());
        closed.release();
        fixture.wait(|| fixture.mic.is_streaming());
        std::thread::sleep(Duration::from_millis(100));
        fixture.play(0.5, 0.3);
        assert!(recording.stop().duration_ms.abs_diff(1000) <= 80);
        assert!(!fixture.saw("lost"));
    }

    #[test]
    fn the_microphone_stays_open_for_the_next_recording_and_then_closes() {
        let fixture = Fixture::new(Duration::from_millis(1500));
        let recording = fixture.start(None);
        // A real microphone keeps sending, and one that does not is taken for broken.
        let (stopped, sending) = channel::<()>();
        let mic = fixture.mic.clone();
        let sender = std::thread::spawn(move || {
            while sending.recv_timeout(Duration::from_millis(5)) == Err(RecvTimeoutError::Timeout) {
                mic.push(&[0.3; 960]);
            }
        });
        recording.stop();
        drop(stopped);
        sender.join().unwrap();
        assert!(fixture.mic.is_streaming(), "still warm");
        // Would fail if the next recording opened the microphone again.
        fixture.mic.fail_next_open(FakeError::PermissionDenied);
        let recording = fixture.start(None);
        fixture.play(0.3, 0.3);
        assert!(recording.stop().duration_ms > 200);
        fixture.wait(|| !fixture.mic.is_streaming());
    }

    #[test]
    fn a_refused_microphone_is_explained() {
        let fixture = Fixture::new(Duration::ZERO);
        fixture.mic.fail_next_open(FakeError::PermissionDenied);
        let seen = fixture.seen.clone();
        let on = move |captured: Captured| {
            if let Captured::Lost(problem) = captured {
                seen.lock().push(problem.message);
            }
        };
        let recording = start(fixture.source.clone(), Keep::Nothing, None, Arc::new(on)).unwrap();
        fixture.wait(|| fixture.saw("Talx is not allowed to use the microphone."));
        assert!(recording.stop().samples.is_empty());
    }
}
