//! Hears a recording while it is running. One half watches the sound and cuts it, the other
//! hears one segment after the other, so little is left to do when you stop.

use super::cut::{Cut, Rules, Segment, Sound};
use super::hear::{cloud_request, engine_name, hear};
use super::{transcribe, words, Heard, OnHeard};
use crate::cloud::{self, LiveCloud};
use crate::{Engine, Request, Result, Transcript, RATE};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use talx_core::{LiveWords, Place, Problem};
use tokio::sync::{mpsc, oneshot};

const REPORT_QUIET_EVERY: usize = RATE as usize / 4;
/// A pause this long may be the end of what you say.
const BREATH_MS: u32 = 320;
/// Between two looks at a sentence that is still being spoken.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// A look that takes longer would only make you wait when you stop.
const LONGEST_LOOK: f32 = 1.5;

pub(super) enum Feed {
    Samples(Arc<Vec<f32>>),
    Finish(oneshot::Sender<Result<Transcript>>),
}

pub(super) async fn run(engine: Engine, request: Request, feed: mpsc::UnboundedReceiver<Feed>, on: OnHeard) {
    let on_device = request.speech.place == Place::Device;
    let _in_use = on_device.then(|| engine.local().in_use());
    if !on_device && request.piece_after_ms.is_none() {
        let (show, wanted) = (on.clone(), request.speech.live_words);
        let on_words = move |words| {
            if wanted {
                show(Heard::Words(words));
            }
        };
        if let Some(Ok(live)) = cloud::live(&engine, &cloud_request(&request), Arc::new(on_words)) {
            return stream(&engine, &request, live, feed, &on).await;
        }
    }
    let (work, jobs) = mpsc::unbounded_channel();
    let open_jobs = AtomicUsize::new(0);
    let desk = Desk { work, open_jobs: &open_jobs };
    tokio::join!(watch(&engine, &request, feed, desk, &on), listen(&engine, &request, jobs, &open_jobs, &on));
}

/// Passes the sound on to a provider that hears live. If that fails, the whole recording is
/// heard at the end.
async fn stream(
    engine: &Engine,
    request: &Request,
    live: Box<dyn LiveCloud>,
    mut feed: mpsc::UnboundedReceiver<Feed>,
    on: &OnHeard,
) {
    let mut live = Some(live);
    let mut watched = Watched::new(engine, request);
    let mut all: Vec<Arc<Vec<f32>>> = Vec::new();
    while let Some(next) = feed.recv().await {
        let samples = match next {
            Feed::Samples(samples) => samples,
            Feed::Finish(reply) => {
                watched.sound.finish();
                let spoke = watched.sound.spoken_until() > 0;
                let _ = reply.send(end_stream(engine, request, live, spoke, &all).await);
                return;
            }
        };
        watched.push(&samples, on);
        if let Some(open) = &mut live {
            if let Err(problem) = open.push(&samples).await {
                log::warn!("hearing live stopped: {:?}", problem.kind);
                live = None;
            }
        }
        all.push(samples);
    }
}

async fn end_stream(
    engine: &Engine,
    request: &Request,
    live: Option<Box<dyn LiveCloud>>,
    spoke: bool,
    all: &[Arc<Vec<f32>>],
) -> Result<Transcript> {
    if !spoke {
        return Ok(words::join(Vec::new(), engine_name(engine, request)));
    }
    if let Some(live) = live {
        match live.finish().await {
            Ok(heard) if !heard.text.trim().is_empty() => return Ok(heard),
            Ok(_) => {}
            Err(problem) => log::warn!("hearing live failed at the end: {:?}", problem.kind),
        }
    }
    let samples = all.iter().flat_map(|part| part.iter().copied()).collect();
    transcribe(engine, Arc::new(samples), request, &|_| {}).await
}

/// The sound, and telling how long it has been quiet.
struct Watched {
    sound: Sound,
    unreported: usize,
}

impl Watched {
    fn new(engine: &Engine, request: &Request) -> Self {
        Self {
            sound: Sound::new(engine.inner.vad.detector(), Rules::of(request.speech.place)),
            unreported: 0,
        }
    }

    fn push(&mut self, samples: &[f32], on: &OnHeard) -> Vec<Segment> {
        let segments = self.sound.push(samples);
        self.unreported += samples.len();
        if self.unreported >= REPORT_QUIET_EVERY {
            self.unreported = 0;
            on(Heard::Quiet { ms: self.sound.quiet_ms() });
        }
        segments
    }
}

enum Job {
    Segment(Segment),
    /// Hear it now, although more may follow.
    Look(Segment),
    PieceEnds,
    Finish(oneshot::Sender<Result<Transcript>>),
}

/// Where the watching half puts work for the hearing half.
struct Desk<'a> {
    work: mpsc::UnboundedSender<Job>,
    open_jobs: &'a AtomicUsize,
}

impl Desk<'_> {
    fn put(&self, job: Job) {
        self.open_jobs.fetch_add(1, Ordering::Relaxed);
        // The other half only ends after `Finish`.
        let _ = self.work.send(job);
    }

    fn is_empty(&self) -> bool {
        self.open_jobs.load(Ordering::Relaxed) == 0
    }
}

async fn watch(
    engine: &Engine,
    request: &Request,
    mut feed: mpsc::UnboundedReceiver<Feed>,
    desk: Desk<'_>,
    on: &OnHeard,
) {
    let mut watched = Watched::new(engine, request);
    let mut looks = Looks { until: 0, last: Instant::now() };
    let mut piece_has_words = false;
    while let Some(next) = feed.recv().await {
        let samples = match next {
            Feed::Samples(samples) => samples,
            Feed::Finish(reply) => {
                watched.sound.finish().into_iter().for_each(|segment| desk.put(Job::Segment(segment)));
                desk.put(Job::Finish(reply));
                return;
            }
        };
        let mut segments = watched.push(&samples, on);
        let sound = &mut watched.sound;
        let piece_ends = request.piece_after_ms.is_some_and(|pause| sound.quiet_ms() >= pause);
        if piece_ends {
            segments.extend(sound.close());
        }
        piece_has_words |= !segments.is_empty();
        segments.into_iter().for_each(|segment| desk.put(Job::Segment(segment)));
        if piece_ends && std::mem::take(&mut piece_has_words) {
            desk.put(Job::PieceEnds);
        }
        // Looking costs nothing but this computer's time. A provider would charge for it.
        if request.speech.place == Place::Device && desk.is_empty() {
            if let Some(segment) = looks.next(engine, request, sound) {
                desk.put(Job::Look(segment));
            }
        }
    }
}

/// Decides when to hear a segment before it is complete: for live words, and in every pause,
/// because if it was the last one the text is there when you stop.
struct Looks {
    /// How far the last look went.
    until: usize,
    last: Instant,
}

impl Looks {
    fn next(&mut self, engine: &Engine, request: &Request, sound: &Sound) -> Option<Segment> {
        let breath = sound.quiet_ms() >= BREATH_MS;
        if sound.spoken_until() <= self.until || !(breath || request.speech.live_words) {
            return None;
        }
        let segment = sound.so_far()?;
        let takes = engine
            .local()
            .expected_seconds(&request.speech.local_model, segment.samples.len())
            .unwrap_or(0.0);
        // Never more than half of the time.
        let wait = Duration::from_secs_f32(2.0 * takes).max(if breath { Duration::ZERO } else { LOOK_EVERY });
        if takes > LONGEST_LOOK || self.last.elapsed() < wait {
            return None;
        }
        *self = Self { until: sound.spoken_until(), last: Instant::now() };
        Some(segment)
    }
}

enum Part {
    Heard(Transcript),
    /// Kept, to try again.
    Missed(Segment),
}

/// What was heard since the last piece.
struct Parts<'a> {
    engine: &'a Engine,
    request: &'a Request,
    parts: Vec<Part>,
}

impl Parts<'_> {
    fn add(&mut self, segment: Segment, result: Result<Transcript>) {
        self.parts.push(match result {
            Ok(heard) => Part::Heard(heard),
            Err(problem) => {
                log::warn!("a part of the recording was not heard: {:?}", problem.kind);
                Part::Missed(segment)
            }
        });
    }

    fn text(&self) -> String {
        self.parts.iter().fold(String::new(), |text, part| match part {
            Part::Heard(heard) => words::append(text, &heard.text),
            Part::Missed(_) => text,
        })
    }

    /// Everything, or a problem and nothing is forgotten.
    async fn take(&mut self) -> std::result::Result<Transcript, Problem> {
        for part in &mut self.parts {
            if let Part::Missed(segment) = part {
                *part = Part::Heard(hear(self.engine, self.request, segment).await?);
            }
        }
        let heard = self.parts.drain(..).filter_map(|part| match part {
            Part::Heard(heard) => Some(heard),
            Part::Missed(_) => None,
        });
        Ok(words::join(heard.collect(), engine_name(self.engine, self.request)))
    }
}

async fn listen(
    engine: &Engine,
    request: &Request,
    mut jobs: mpsc::UnboundedReceiver<Job>,
    open_jobs: &AtomicUsize,
    on: &OnHeard,
) {
    let mut parts = Parts { engine, request, parts: Vec::new() };
    let mut look: Option<(Cut, Transcript)> = None;
    let show = |parts: &Parts, moving: &str| {
        if request.speech.live_words {
            let settled = parts.text();
            let all = words::append(settled.clone(), moving);
            on(Heard::Words(LiveWords { moving: all[settled.len()..].into(), settled }));
        }
    };
    while let Some(job) = jobs.recv().await {
        match job {
            Job::Look(segment) => {
                if let Ok(heard) = hear(engine, request, &segment).await {
                    show(&parts, &heard.text);
                    look = Some((segment.cut, heard));
                }
            }
            Job::Segment(segment) => {
                let result = match look.take() {
                    Some((cut, heard)) if cut == segment.cut => Ok(heard),
                    _ => hear(engine, request, &segment).await,
                };
                parts.add(segment, result);
                show(&parts, "");
            }
            Job::PieceEnds => {
                // If a part is still missing, it all comes with the next piece.
                if let Ok(piece) = parts.take().await {
                    if !piece.text.is_empty() {
                        on(Heard::Piece(piece));
                    }
                }
            }
            Job::Finish(reply) => {
                let _ = reply.send(parts.take().await);
                return;
            }
        }
        open_jobs.fetch_sub(1, Ordering::Relaxed);
    }
}
