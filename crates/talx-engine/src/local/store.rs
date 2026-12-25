//! The model files on disk: what is there, getting more, removing them.

use super::catalog::Entry;
use super::download::{fetch, Progress};
use crate::{problem, Result};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use talx_core::{LocalModel, ModelState, ProblemKind};
use tokio::sync::watch;

pub(super) type OnModel = Arc<dyn Fn(LocalModel) + Send + Sync>;

pub(super) struct Store {
    folder: PathBuf,
    host: String,
    entries: Vec<Entry>,
    /// What cannot be seen from the files alone.
    busy: Mutex<HashMap<&'static str, Busy>>,
    speeds: Mutex<HashMap<String, f32>>,
    on_model: OnModel,
}

enum Busy {
    Fetching {
        progress: Progress,
        cancel: watch::Sender<bool>,
    },
    /// The engine could not use the file.
    Broken,
}

impl Store {
    pub fn new(folder: PathBuf, host: String, entries: Vec<Entry>, on_model: OnModel) -> Self {
        let speeds =
            std::fs::read(folder.join(SPEEDS)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            folder,
            host,
            entries,
            busy: Mutex::default(),
            speeds: Mutex::new(speeds.unwrap_or_default()),
            on_model,
        }
    }

    pub fn models(&self) -> Vec<LocalModel> {
        self.entries.iter().map(|entry| self.describe(entry)).collect()
    }

    pub fn entry(&self, id: &str) -> Result<&Entry> {
        self.entries.iter().find(|entry| entry.id == id).ok_or_else(|| {
            let mut unknown = problem(
                ProblemKind::ModelMissing,
                "This speech model is no longer offered. Pick another one in the settings.",
            );
            unknown.action = Some("Pick a model".into());
            unknown
        })
    }

    /// The file of a model that is ready for use.
    pub fn ready(&self, id: &str) -> Result<PathBuf> {
        let entry = self.entry(id)?;
        match self.describe(entry).state {
            ModelState::Ready => Ok(self.path(entry)),
            ModelState::Broken => Err(self.broken(entry)),
            _ => {
                let mut missing = problem(
                    ProblemKind::ModelMissing,
                    format!("{} is not on this computer yet. Download it first.", entry.name),
                );
                missing.action = Some("Download".into());
                Err(missing)
            }
        }
    }

    pub fn mark_broken(&self, id: &str) -> talx_core::Problem {
        let Ok(entry) = self.entry(id) else {
            return problem(
                ProblemKind::ModelBroken,
                "This speech model cannot be used. Pick another one in the settings.",
            );
        };
        self.busy.lock().insert(entry.id, Busy::Broken);
        self.tell(entry);
        self.broken(entry)
    }

    fn broken(&self, entry: &Entry) -> talx_core::Problem {
        let mut broken = problem(
            ProblemKind::ModelBroken,
            format!("The file of {} is damaged. Download it again.", entry.name),
        );
        broken.action = Some("Download again".into());
        broken
    }

    pub async fn download(&self, id: &str) -> Result<()> {
        let entry = self.entry(id)?;
        let state = self.describe(entry).state;
        if matches!(state, ModelState::Ready | ModelState::Downloading | ModelState::Checking) {
            return Ok(());
        }
        if state == ModelState::Broken {
            remove(&self.path(entry)).map_err(|error| cannot_write(&error))?;
        }
        let (cancel, mut cancelled) = watch::channel(false);
        self.busy.lock().insert(entry.id, Busy::Fetching { progress: Progress::default(), cancel });
        // Also when the caller gives up on this future.
        let _done = OnDrop(|| {
            self.busy.lock().remove(entry.id);
            self.tell(entry);
        });
        let url = format!("{}/{}/resolve/{}/{}", self.host, entry.repo, entry.revision, entry.file);
        let on_progress = |now: Progress| {
            if let Some(Busy::Fetching { progress, .. }) = self.busy.lock().get_mut(entry.id) {
                *progress = now;
            }
            self.tell(entry);
        };
        let (path, part) = (self.path(entry), self.part(entry));
        tokio::select! {
            result = fetch(&url, entry, &path, &part, &on_progress) => result,
            // What is there already stays for the next time.
            _ = cancelled.changed() => Ok(()),
        }
    }

    pub fn cancel_download(&self, id: &str) {
        if let Some(Busy::Fetching { cancel, .. }) = self.busy.lock().get(id) {
            let _ = cancel.send(true);
        }
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let entry = self.entry(id)?;
        self.cancel_download(id);
        for path in [self.path(entry), self.part(entry)] {
            // Windows keeps a file until the program that used it is really gone.
            let mut tries = 0;
            while let Err(error) = remove(&path) {
                tries += 1;
                if tries == 10 {
                    log::warn!("cannot delete a model: {:?}", error.kind());
                    return Err(problem(
                        ProblemKind::Unknown,
                        format!("{} is still in use. Try again in a moment.", entry.name),
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let mut busy = self.busy.lock();
        if matches!(busy.get(id), Some(Busy::Broken)) {
            busy.remove(id);
        }
        drop(busy);
        self.tell(entry);
        Ok(())
    }

    /// Remembers how fast this computer is with a model, so the app can say so.
    pub fn learn_speed(&self, id: &str, seconds: f32, samples: usize) {
        let minutes = samples as f32 / (60.0 * crate::RATE as f32);
        // Very short recordings say more about the start than about the speed.
        if minutes < 0.05 || !seconds.is_finite() {
            return;
        }
        let now = seconds / minutes;
        let mut speeds = self.speeds.lock();
        let learned = speeds.get(id).map_or(now, |before| before * 0.7 + now * 0.3);
        speeds.insert(id.to_string(), learned);
        let written = serde_json::to_vec(&*speeds)
            .map_err(std::io::Error::from)
            .and_then(|json| std::fs::write(self.folder.join(SPEEDS), json));
        if let Err(error) = written {
            log::warn!("cannot remember the speed of a model: {:?}", error.kind());
        }
    }

    /// Seconds for one minute of sound, once it was measured.
    pub fn speed(&self, id: &str) -> Option<f32> {
        self.speeds.lock().get(id).copied()
    }

    fn path(&self, entry: &Entry) -> PathBuf {
        self.folder.join(entry.file)
    }

    fn part(&self, entry: &Entry) -> PathBuf {
        self.folder.join(format!("{}.part", entry.file))
    }

    fn tell(&self, entry: &Entry) {
        (self.on_model)(self.describe(entry));
    }

    fn describe(&self, entry: &Entry) -> LocalModel {
        let size = |path: PathBuf| std::fs::metadata(path).ok().map(|metadata| metadata.len());
        let (state, downloaded) = match self.busy.lock().get(entry.id) {
            Some(Busy::Fetching { progress, .. }) if progress.checking => {
                (ModelState::Checking, progress.bytes)
            }
            Some(Busy::Fetching { progress, .. }) => (ModelState::Downloading, progress.bytes),
            Some(Busy::Broken) => (ModelState::Broken, 0),
            None => match size(self.path(entry)) {
                Some(bytes) if bytes == entry.bytes => (ModelState::Ready, bytes),
                Some(_) => (ModelState::Broken, 0),
                None => (ModelState::Absent, size(self.part(entry)).unwrap_or(0)),
            },
        };
        LocalModel {
            id: entry.id.into(),
            name: entry.name.into(),
            blurb: entry.blurb.into(),
            size_bytes: entry.bytes,
            languages: entry.languages.iter().map(ToString::to_string).collect(),
            language_note: entry.language_note.into(),
            licence: entry.licence.into(),
            credit: entry.credit.into(),
            recommended: entry.recommended,
            state,
            downloaded_bytes: downloaded,
            seconds_per_minute: self.speed(entry.id),
            streaming: entry.streaming,
        }
    }
}

const SPEEDS: &str = "speed.json";

pub(super) fn cannot_write(error: &std::io::Error) -> talx_core::Problem {
    log::warn!("cannot store a model: {:?}", error.kind());
    match error.kind() {
        ErrorKind::StorageFull => problem(
            ProblemKind::StorageFull,
            "Your disk is full. Free some space and start the download again.",
        ),
        _ => problem(
            ProblemKind::Unknown,
            "Talx cannot write to its models folder. Check that your disk is not write-protected.",
        ),
    }
}

fn remove(path: &std::path::Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

struct OnDrop<F: FnMut()>(F);

impl<F: FnMut()> Drop for OnDrop<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}
