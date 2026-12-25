//! Work that must happen one after the other: texts arrive in apps in the order they were spoken.

use std::future::Future;
use std::pin::Pin;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

type Job = Pin<Box<dyn Future<Output = ()> + Send>>;

#[derive(Clone)]
pub struct Queue(mpsc::UnboundedSender<Job>);

impl Queue {
    pub fn new(runtime: &Handle) -> Self {
        let (send, mut jobs) = mpsc::unbounded_channel::<Job>();
        runtime.spawn(async move {
            while let Some(job) = jobs.recv().await {
                // A task of its own, so a fault in one job does not end the queue.
                if let Err(e) = tokio::spawn(job).await {
                    log::error!("work after a recording broke off: {e}");
                }
            }
        });
        Self(send)
    }

    pub fn push(&self, job: impl Future<Output = ()> + Send + 'static) {
        // Fails only when the app is closing.
        let _ = self.0.send(Box::pin(job));
    }
}
