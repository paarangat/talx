//! Speech models that run on this computer.

mod catalog;
mod download;
mod process;
mod protocol;
mod store;
mod worker;

pub(crate) use worker::main as worker_main;

use crate::{problem, EngineConfig, Result, Transcript, RATE};
use process::{Launch, Process, Trouble};
use protocol::{Fault, Hear};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use store::Store;
use talx_core::{LocalModel, Problem, ProblemKind};
use tokio::runtime::Handle;
use tokio::sync::Mutex;

pub const WORKER_FLAG: &str = "--engine-worker";

/// After [`Local::warm`], even with "free the memory at once": the recording is still to come.
const WARM_FOR: Duration = Duration::from_secs(60);

pub struct Local {
    shared: Arc<Shared>,
}

struct Shared {
    store: Store,
    process: Mutex<Process>,
    runtime: Handle,
    keep_ready_minutes: AtomicU32,
    /// Recordings being heard right now. While there are any, the model stays loaded.
    users: AtomicUsize,
    /// Counts up with every use, so an old timer does not end a process that is in use again.
    uses: AtomicU64,
}

impl Local {
    pub(crate) fn new(config: &EngineConfig, on_model: Arc<dyn Fn(LocalModel) + Send + Sync>) -> Self {
        let folder = config.data_dir.join("models");
        let launch = Launch {
            program: config.worker_exe.clone(),
            arguments: vec![WORKER_FLAG.into()],
            environment: Vec::new(),
        };
        Self::with(Store::new(folder, catalog::HOST.into(), catalog::MODELS.to_vec(), on_model), launch)
    }

    fn with(store: Store, launch: Launch) -> Self {
        let shared = Shared {
            store,
            process: Mutex::new(Process::new(launch)),
            runtime: Handle::current(),
            keep_ready_minutes: AtomicU32::new(5),
            users: AtomicUsize::new(0),
            uses: AtomicU64::new(0),
        };
        Self { shared: Arc::new(shared) }
    }

    pub fn models(&self) -> Vec<LocalModel> {
        self.shared.store.models()
    }

    /// Resumable, checked against a pinned hash, moved into place only when it matches.
    /// Also `Ok` when it was cancelled; the model's state says how far it got.
    pub async fn download(&self, id: &str) -> Result<()> {
        self.shared.store.download(id).await
    }

    /// Keeps what is there, so the next download continues.
    pub fn cancel_download(&self, id: &str) {
        self.shared.store.cancel_download(id);
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        // The engine may still have the file open.
        match self.shared.process.try_lock() {
            Ok(mut process) => process.kill(),
            Err(_) => {
                return Err(problem(
                    ProblemKind::Unknown,
                    "Talx is using this model right now. Try again when it is done.",
                ))
            }
        }
        self.shared.store.delete(id)
    }

    pub(crate) fn warm(&self, id: &str) {
        self.get_ready(id, None, WARM_FOR);
    }

    /// Lets the model hear a second of nothing. That makes the graphics card do everything once
    /// that it does only the first time, which can take all of a computer's attention.
    pub(crate) fn rehearse(&self, id: &str) {
        self.get_ready(id, Some(Hear::default()), Duration::ZERO);
    }

    fn get_ready(&self, id: &str, hear: Option<Hear>, stay: Duration) {
        let Ok(path) = self.shared.store.ready(id) else {
            // The recording will say so.
            return;
        };
        let nothing = vec![0.0; if hear.is_some() { RATE as usize } else { 0 }];
        let shared = self.shared.clone();
        self.shared.runtime.spawn(async move {
            let begun = Instant::now();
            match shared.process.lock().await.ask(&path, hear, &nothing).await {
                Ok(_) => {
                    log::info!("the speech model was ready after {:.1} s", begun.elapsed().as_secs_f32())
                }
                Err(trouble) => {
                    log::warn!("cannot get the speech model ready ahead of time: {trouble:?}");
                }
            }
            Shared::end_when_idle(&shared, stay);
        });
    }

    /// Frees the model's memory after this many idle minutes. 0 frees it at once.
    pub fn set_keep_ready(&self, minutes: u32) {
        self.shared.keep_ready_minutes.store(minutes, Ordering::Relaxed);
        Shared::end_when_idle(&self.shared, Duration::ZERO);
    }

    pub(crate) fn runtime(&self) -> &Handle {
        &self.shared.runtime
    }

    pub(crate) fn name(&self, id: &str) -> String {
        self.shared.store.entry(id).map(|entry| entry.name.to_string()).unwrap_or_default()
    }

    /// How long hearing this much sound takes here. `None` until it was measured.
    pub(crate) fn expected_seconds(&self, id: &str, samples: usize) -> Option<f32> {
        self.shared.store.speed(id).map(|per_minute| per_minute * samples as f32 / (60.0 * RATE as f32))
    }

    /// Keeps the model loaded until the result is dropped.
    pub(crate) fn in_use(&self) -> InUse {
        self.shared.users.fetch_add(1, Ordering::AcqRel);
        InUse(self.shared.clone())
    }

    /// The words as the model gives them. At most about 30 seconds of sound, with speech in it.
    pub(crate) async fn transcribe(
        &self,
        model: &str,
        samples: Arc<Vec<f32>>,
        language: Option<&str>,
        vocabulary: &[String],
    ) -> Result<Transcript> {
        let engine = self.shared.store.entry(model)?.name.to_string();
        let path = self.shared.store.ready(model)?;
        let _in_use = self.in_use();
        let hear = Hear { language: language.map(String::from), vocabulary: vocabulary.to_vec() };
        let count = samples.len();
        // On a task of its own: a question must run to its end even if nobody waits any more.
        let shared = self.shared.clone();
        let asked =
            tokio::spawn(async move { shared.process.lock().await.ask(&path, Some(hear), &samples).await });
        match asked.await {
            Ok(Ok(words)) => {
                self.shared.store.learn_speed(model, words.seconds, count);
                Ok(Transcript { text: words.text, language: words.language, engine })
            }
            Ok(Err(trouble)) => Err(self.explain(&trouble, model, &engine)),
            Err(_) => Err(self.explain(&Trouble::Crashed, model, &engine)),
        }
    }

    fn explain(&self, trouble: &Trouble, model: &str, name: &str) -> Problem {
        match trouble {
            Trouble::Fault(Fault::BrokenModel) => self.shared.store.mark_broken(model),
            Trouble::Fault(Fault::OldProcessor) => {
                problem(ProblemKind::Unknown, "The processor of this computer is too old for speech models. Pick an internet provider in the settings.")
            }
            Trouble::Fault(Fault::Failed) => {
                problem(ProblemKind::Unknown, format!("{name} could not handle this recording. Your recording is safe. Try again or pick another model."))
            }
            Trouble::Crashed => {
                problem(ProblemKind::Unknown, format!("{name} stopped working twice. Your recording is safe. Try again or pick another model."))
            }
            Trouble::Stuck => problem(ProblemKind::TimedOut, format!("{name} took too long. Your recording is safe. Try again or pick a smaller model.")),
        }
    }
}

impl Shared {
    fn end_when_idle(shared: &Arc<Self>, at_least: Duration) {
        let minutes = shared.keep_ready_minutes.load(Ordering::Relaxed);
        let wait = at_least.max(Duration::from_secs(u64::from(minutes) * 60));
        let this_use = shared.uses.fetch_add(1, Ordering::AcqRel) + 1;
        let weak = Arc::downgrade(shared);
        shared.runtime.spawn(async move {
            tokio::time::sleep(wait).await;
            // The app may have closed the engine in the meantime.
            let Some(shared) = weak.upgrade() else {
                return;
            };
            let mut process = shared.process.lock().await;
            let idle =
                shared.users.load(Ordering::Acquire) == 0 && shared.uses.load(Ordering::Acquire) == this_use;
            if idle {
                process.end().await;
            }
        });
    }
}

pub(crate) struct InUse(Arc<Shared>);

impl Drop for InUse {
    fn drop(&mut self) {
        if self.0.users.fetch_sub(1, Ordering::AcqRel) == 1 {
            Shared::end_when_idle(&self.0, Duration::ZERO);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::process::tests::fake_launch;
    use super::*;
    use talx_core::ModelState;

    /// Models that are files with a name; the fake engine behaves as the name says.
    pub(crate) fn fake(folder: &std::path::Path, models: &[&'static str]) -> Local {
        let entries = models.iter().map(|&name| {
            std::fs::write(folder.join(name), "x").unwrap();
            catalog::Entry { id: name, file: name, bytes: 1, ..catalog::MODELS[0].clone() }
        });
        Local::with(
            Store::new(folder.to_path_buf(), String::new(), entries.collect(), Arc::new(|_| {})),
            fake_launch(),
        )
    }

    async fn running(local: &Local) -> bool {
        local.shared.process.lock().await.process_id().is_some()
    }

    async fn wait_for_the_end(local: &Local) {
        for _ in 0..200 {
            if !running(local).await {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("the engine process is still there");
    }

    #[tokio::test]
    async fn the_model_leaves_memory_when_nobody_needs_it() {
        let folder = tempfile::tempdir().unwrap();
        let local = fake(folder.path(), &["good"]);
        local.warm("good");
        while !running(&local).await {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let in_use = local.in_use();
        local.set_keep_ready(0);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(running(&local).await, "a recording is still going on");
        drop(in_use);
        wait_for_the_end(&local).await;

        let words = local.transcribe("good", Arc::new(vec![0.1; 16_000]), None, &[]).await.unwrap();
        assert_eq!((words.text.as_str(), words.engine.as_str()), ("16000 samples, ", "Parakeet v3"));
        wait_for_the_end(&local).await;
    }

    #[tokio::test]
    async fn a_rehearsal_gets_the_engine_ready_and_leaves_no_trace() {
        let folder = tempfile::tempdir().unwrap();
        let local = fake(folder.path(), &["good"]);
        local.rehearse("not here");
        assert!(!running(&local).await);
        local.rehearse("good");
        while !running(&local).await {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // It is slower than the real thing, so nothing may be learned from it.
        assert_eq!(local.expected_seconds("good", 16_000), None);
    }

    #[tokio::test]
    async fn problems_with_a_model_are_explained() {
        let folder = tempfile::tempdir().unwrap();
        let local = fake(folder.path(), &["broken", "crashes"]);
        let sound = Arc::new(vec![0.1; 16_000]);
        let broken = local.transcribe("broken", sound.clone(), None, &[]).await.unwrap_err();
        assert_eq!(broken.kind, ProblemKind::ModelBroken);
        assert_eq!(local.models()[0].state, ModelState::Broken);
        local.delete("broken").unwrap();
        assert_eq!(local.models()[0].state, ModelState::Absent);
        let crashed = local.transcribe("crashes", sound, None, &[]).await.unwrap_err();
        assert!(crashed.message.contains("Your recording is safe"));
    }

    #[tokio::test]
    async fn giving_up_on_an_answer_does_not_confuse_the_next_one() {
        let folder = tempfile::tempdir().unwrap();
        let local = fake(folder.path(), &["good"]);
        let long = local.transcribe("good", Arc::new(vec![0.1; 4_000_000]), None, &[]);
        assert!(tokio::time::timeout(Duration::from_millis(1), long).await.is_err());
        let words = local.transcribe("good", Arc::new(vec![0.1; 5]), None, &[]).await.unwrap();
        assert_eq!(words.text, "5 samples, ");
    }
}
