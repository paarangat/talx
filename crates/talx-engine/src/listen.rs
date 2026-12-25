//! Turns a live recording into words while it is still running.

mod cut;
mod hear;
mod live;
mod words;

use crate::{problem, Engine, Request, Result, Transcript};
use cut::{Rules, Segment};
use std::sync::Arc;
use talx_core::{LiveWords, Problem, ProblemKind};
use tokio::sync::{mpsc, oneshot};
use tokio::task::AbortHandle;

#[derive(Clone, Debug)]
pub enum Heard {
    /// `settled` followed directly by `moving` is the text so far.
    Words(LiveWords),
    /// Keep-listening mode: a finished piece, ready to be written.
    Piece(Transcript),
    /// How long nobody has spoken, about four times a second. For stopping after silence.
    Quiet { ms: u32 },
}

type OnHeard = Arc<dyn Fn(Heard) + Send + Sync>;

/// Dropping it is the same as [`Listener::cancel`].
pub struct Listener {
    feed: mpsc::UnboundedSender<live::Feed>,
    task: AbortHandle,
}

impl Listener {
    pub(crate) fn start(engine: Engine, request: Request, on: OnHeard) -> Self {
        let (feed, incoming) = mpsc::unbounded_channel();
        let runtime = engine.local().runtime().clone();
        let task = runtime.spawn(live::run(engine, request, incoming, on)).abort_handle();
        Self { feed, task }
    }

    /// Never blocks.
    pub fn push(&self, samples: Arc<Vec<f32>>) {
        // It only fails after a crash of the task, which `finish` reports.
        let _ = self.feed.send(live::Feed::Samples(samples));
    }

    /// Everything said, once the last sample is through. In keep-listening mode the pieces
    /// already sent are not repeated.
    pub async fn finish(self) -> Result<Transcript> {
        let (reply, answer) = oneshot::channel();
        let _ = self.feed.send(live::Feed::Finish(reply));
        answer.await.unwrap_or_else(|_| Err(stopped()))
    }

    pub fn cancel(self) {}
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn stopped() -> Problem {
    problem(
        ProblemKind::Unknown,
        "Talx could not turn this recording into text. Your recording is safe. Try again.",
    )
}

/// Hears a finished recording piece by piece, so an hour needs no more memory than a minute.
pub(crate) async fn transcribe(
    engine: &Engine,
    samples: Arc<Vec<f32>>,
    request: &Request,
    progress: &(dyn Fn(f32) + Send + Sync),
) -> Result<Transcript> {
    progress(0.0);
    let (judge, all, rules) = (engine.clone(), samples.clone(), Rules::of(request.speech.place));
    let cuts = tokio::task::spawn_blocking(move || cut::plan(judge.inner.vad.detector(), &all, rules));
    let cuts = cuts.await.map_err(|_| stopped())?;
    let mut heard = Vec::with_capacity(cuts.len());
    for cut in cuts {
        let segment = Segment { samples: Arc::new(samples[cut.start..cut.end].to_vec()), cut };
        heard.push(hear::hear(engine, request, &segment).await?);
        progress(cut.end as f32 / samples.len() as f32);
    }
    progress(1.0);
    Ok(words::join(heard, hear::engine_name(engine, request)))
}

#[cfg(test)]
mod tests;
