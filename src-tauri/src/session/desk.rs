//! The work after a recording: words, tidying, writing them down, saving them. Used by the live
//! session, by "try again" and by recovery after a crash, so all three behave the same.

use super::machine::{End, EndKind, Event};
use super::take::{blank_row, plain_style, Gate, HeardTake, Stop, Take, Target, Written, EDIT_STYLE};
use super::text::{self, Piece};
use super::world::{Ear, Mic, Samples, World};
use crate::notes;
use parking_lot::Mutex;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use talx_core::store::Store;
use talx_core::*;
use talx_engine::{problem, Request, Transcript};
use talx_platform::{Insert, Inserted};
use tokio::task::{spawn_blocking, JoinHandle};

/// Shared with the microphone, which feeds it until the last sample.
pub type SharedEar = Arc<Mutex<Option<Box<dyn Ear>>>>;
type Delivered = (Delivery, Option<String>, Option<Problem>);

/// A shorter gap costs a syllable at most, which is not worth a message.
const NOTICEABLE_GAP_MS: u32 = 300;

pub struct Desk {
    pub world: Arc<dyn World>,
    pub store: Store,
    pub audio_dir: PathBuf,
    /// Tells the session what happened.
    pub tell: Box<dyn Fn(Event) + Send + Sync>,
    /// A private recording that failed lives only here, until it is tried again or the next
    /// recording begins.
    pub unsaved: Mutex<Option<(Arc<Take>, Samples)>>,
}

impl Desk {
    pub fn audio_path(&self, id: &str) -> PathBuf {
        self.audio_dir.join(format!("{id}.wav"))
    }

    pub fn style_for(&self, app: Option<&AppRef>) -> Style {
        self.store.style_for(app).unwrap_or_else(|e| {
            log::error!("could not read the styles: {e}");
            plain_style()
        })
    }

    pub fn request(&self, settings: &Settings, piece_after_ms: Option<u32>) -> Request {
        let vocabulary = self.store.words().unwrap_or_default().into_iter().map(|w| w.word).collect();
        Request { speech: settings.speech.clone(), vocabulary, piece_after_ms }
    }

    // ───────────────────────────── Hearing ─────────────────────────────

    /// Closes the microphone, notes what was recorded, and gets the words. `None` when the take
    /// was dropped meanwhile.
    pub async fn hear_live(&self, take: &Take, mic: Box<dyn Mic>, ear: SharedEar) -> Option<HeardTake> {
        let recording = spawn_blocking(move || mic.stop()).await;
        let ear = ear.lock().take();
        let samples = match recording {
            Ok(recording) => {
                if recording.missing_ms >= NOTICEABLE_GAP_MS {
                    take.written.lock().problem = Some(sound_missing(recording.missing_ms));
                }
                let mut row = take.row.lock();
                row.dictation.duration_ms = recording.duration_ms;
                row.dictation.levels = recording.levels;
                row.dictation.has_audio = take.keep && recording.path.is_some_and(|p| p.exists());
                recording.samples
            }
            // The file on disk is still good; retry works from it.
            Err(_) => Samples::default(),
        };
        // Dropped at once: nothing of it reaches the database.
        if !take.is_dropped() {
            self.save(take);
        }
        if take.go_on().await.is_err() {
            if let Some(ear) = ear {
                ear.cancel();
            }
            return None;
        }
        let words = match ear {
            Some(ear) => patiently(take, ear.finish()).await,
            None => Err(broken()),
        };
        Some(HeardTake { words, samples })
    }

    /// The words of a recording that is already finished.
    pub async fn hear_again(&self, take: &Take, samples: Option<Samples>) -> HeardTake {
        let samples = match samples {
            Some(samples) => Ok(samples),
            None => {
                let (world, path) = (self.world.clone(), self.audio_path(&take.dictation_id()));
                spawn_blocking(move || world.read_audio(&path))
                    .await
                    .unwrap_or_else(|_| Err(broken()))
                    .map(Arc::new)
            }
        };
        let samples = match samples {
            Ok(samples) => samples,
            Err(problem) => return HeardTake { words: Err(problem), samples: Samples::default() },
        };
        {
            // After a crash the row has no print and no length yet.
            let mut row = take.row.lock();
            if row.dictation.levels.is_empty() {
                row.dictation.levels = talx_engine::audio::levels_of(&samples);
                row.dictation.duration_ms = (samples.len() as u64 * 1000 / talx_engine::RATE as u64) as u32;
            }
        }
        let request = self.request(&take.settings, None);
        let words = patiently(take, self.world.transcribe(samples.clone(), &request, Box::new(|_| {}))).await;
        HeardTake { words, samples }
    }

    // ───────────────────────────── From words to the end ─────────────────────────────

    /// Takes a recording to its end and tells the session. `None` when it was dropped.
    pub async fn conclude(
        self: Arc<Self>,
        take: Arc<Take>,
        hearing: JoinHandle<Option<HeardTake>>,
    ) -> Option<End> {
        let (desk, same) = (self.clone(), take.clone());
        // On a task of its own, so a fault in one recording cannot stop the ones after it.
        let work = tokio::spawn(async move {
            let heard = hearing
                .await
                .unwrap_or_else(|_| Some(HeardTake { words: Err(broken()), samples: Samples::default() }));
            desk.finish(&same, heard).await
        });
        let end = work.await.unwrap_or_else(|_| Some(self.fail(&take, broken(), Samples::default())));
        let empty = take.row.lock().dictation.text.is_empty();
        let left_something = end.as_ref().is_some_and(|e| e.kind == EndKind::Failed || !empty);
        if !left_something {
            self.discard(&take);
        }
        if let Some(end) = end.clone() {
            (self.tell)(Event::Done { take: take.id, end });
        }
        end
    }

    /// Everything after the words.
    async fn finish(&self, take: &Arc<Take>, heard: Option<HeardTake>) -> Option<End> {
        let HeardTake { words, samples } = heard?;
        let result = match (self.write_waiting(take).await, words) {
            (Err(stop), _) => Err(stop),
            (Ok(()), Err(problem)) => Err(Stop::Failed(problem)),
            (Ok(()), Ok(words)) => self.use_words(take, words).await,
        };
        match result {
            Ok(end) => Some(end),
            Err(Stop::Dropped) => None,
            Err(Stop::Failed(problem)) => Some(self.fail(take, problem, samples)),
        }
    }

    async fn use_words(&self, take: &Take, words: Transcript) -> Result<End, Stop> {
        take.go_on().await?;
        match take.mode {
            SessionMode::Edit => self.edit(take, words).await,
            _ => self.write_down(take, words).await,
        }
    }

    async fn write_down(&self, take: &Take, words: Transcript) -> Result<End, Stop> {
        self.write_piece(take, words).await?;
        let written = std::mem::take(&mut *take.written.lock());
        let whole = text::join(&written.pieces);
        if whole.cleaned.text.trim().is_empty() {
            if !written.acted && take.had_sound() {
                return Err(no_words().into());
            }
            let kind = if written.acted { EndKind::Written } else { EndKind::NothingHeard };
            return Ok(End { kind, app_name: written.app_name, problem: written.problem, ..End::default() });
        }
        let (used_words, used_snippets) =
            (whole.cleaned.used_words.clone(), whole.cleaned.used_snippets.clone());
        text::fill(
            &mut take.row.lock(),
            whole,
            &written.engine,
            take.settings.speech.place,
            written.guard.clone(),
        );
        self.count_uses(&used_words, &used_snippets);
        Ok(self.close(take, written))
    }

    /// Tidies one stretch of words and writes it.
    async fn write_piece(&self, take: &Take, words: Transcript) -> Result<(), Stop> {
        if words.text.trim().is_empty() {
            return Ok(());
        }
        let job = text::Job {
            heard: &words.text,
            language: words.language.as_deref(),
            style: &take.style,
            strength: take.style.strength,
            settings: &take.settings,
        };
        let id = take.id;
        let tidied =
            text::tidy(&*self.world, &self.store, job, || (self.tell)(Event::Tidying { take: id })).await;
        take.go_on().await?;

        let cleaned = tidied.cleaned;
        let mut trouble = None;
        if cleaned.scratch_previous {
            take.written.lock().pieces.pop();
            if take.target == Target::App && !self.undo_insert().await {
                trouble = Some(problem(
                    ProblemKind::Unknown,
                    "Talx could not take back the last text. Undo it in the app itself.",
                ));
            }
        }
        // Without a space at the end of every piece, the next one would run into it.
        let glue = take.written.lock().pieces.last().is_some_and(|p| !p.cleaned.text.ends_with('\n'))
            && !take.settings.output.trailing_space;
        let text = if glue && !cleaned.text.is_empty() {
            format!(" {}", cleaned.text)
        } else {
            cleaned.text.clone()
        };
        let (delivery, app_name, problem) = self.deliver(take, &text, cleaned.press_enter).await?;

        let stop = cleaned.stop_listening;
        {
            let mut written = take.written.lock();
            written.acted |= cleaned.scratch_previous || cleaned.press_enter || stop;
            if !cleaned.text.is_empty() {
                written.pieces.push(Piece { heard: words.text.clone(), cleaned });
            }
            written.engine = Transcript { text: String::new(), ..words };
            written.guard = tidied.guard.or(written.guard.take());
            // One piece on the clipboard is enough to say so at the end.
            if written.delivery != Some(Delivery::Copied) {
                written.delivery = Some(delivery);
            }
            written.app_name = app_name.or(written.app_name.take());
            written.problem = trouble.or(problem).or(written.problem.take());
        }
        if stop {
            (self.tell)(Event::StopAsked { take: id });
        }
        Ok(())
    }

    /// Writes what was heard up to the last pause. Keep-listening mode only.
    pub async fn write_waiting(&self, take: &Take) -> Result<(), Stop> {
        while let Some(words) = take.next_piece() {
            self.write_piece(take, words).await?;
            let event = {
                let written = take.written.lock();
                let words = written.pieces.iter().map(|p| cleanup::count_words(&p.cleaned.text)).sum();
                let (app_name, problem) = (written.app_name.clone(), written.problem.clone());
                Event::Piece { take: take.id, words, app_name, problem }
            };
            (self.tell)(event);
        }
        Ok(())
    }

    /// The words are an instruction for the text that was selected.
    async fn edit(&self, take: &Take, words: Transcript) -> Result<End, Stop> {
        let Some(selected) = take.selection().await else { return Err(nothing_selected().into()) };
        if words.text.trim().is_empty() {
            return if take.had_sound() { Err(no_words().into()) } else { Ok(End::default()) };
        }
        {
            // From here on the row can be tried again, also after a restart.
            let mut row = take.row.lock();
            row.dictation.raw = words.text.clone();
            if !take.had_text {
                row.marks = vec![Mark { kind: MarkKind::Removed, text: selected.clone(), change: None }];
            }
        }
        (self.tell)(Event::Tidying { take: take.id });
        let dictionary = self.store.words().unwrap_or_default();
        let prompt = prompt::edit(&selected, &words.text, &dictionary);
        let answer = text::ask(&*self.world, &take.settings.writing, &prompt).await?;
        let answer = with_same_edges(&selected, &answer);
        take.go_on().await?;

        let (delivery, app_name, problem) = self.deliver_exactly(take, &answer).await;
        let (marks, changes) = marks::compare(&selected, &answer);
        let piece = Piece {
            heard: words.text.clone(),
            cleaned: cleanup::Cleaned { text: answer, marks, changes, ..Default::default() },
        };
        text::fill(&mut take.row.lock(), piece, &words, take.settings.speech.place, None);
        let problem = problem.or(take.written.lock().problem.take());
        let written = Written { delivery: Some(delivery), app_name, problem, ..Written::default() };
        Ok(self.close(take, written))
    }

    // ───────────────────────────── Writing ─────────────────────────────

    async fn deliver(&self, take: &Take, text: &str, press_enter: bool) -> Result<Delivered, Stop> {
        match take.target {
            Target::Nowhere => Ok((Delivery::Nowhere, None, None)),
            Target::Note => {
                if !text.is_empty() {
                    self.put_into_note(take, text)?;
                }
                Ok((Delivery::Note, None, None))
            }
            Target::App => {
                let mut text = text.to_string();
                let space = take.settings.output.trailing_space && !press_enter;
                if space && !text.is_empty() && !text.ends_with(char::is_whitespace) {
                    text.push(' ');
                }
                Ok(self.insert(&take.settings, text, press_enter).await)
            }
        }
    }

    /// For edits: the selection is replaced, so nothing may be added around the text.
    async fn deliver_exactly(&self, take: &Take, text: &str) -> Delivered {
        match take.target {
            Target::App => self.insert(&take.settings, text.to_string(), false).await,
            _ => (Delivery::Nowhere, None, None),
        }
    }

    /// Writes into the app in front. Whatever goes wrong, the text ends on the clipboard.
    pub async fn insert(&self, settings: &Settings, text: String, press_enter: bool) -> Delivered {
        if text.is_empty() && !press_enter {
            return (Delivery::Nowhere, None, None);
        }
        let world = self.world.clone();
        let request = Insert {
            text,
            method: settings.output.method,
            restore_clipboard: settings.output.restore_clipboard,
            press_enter,
        };
        let done = spawn_blocking(move || {
            let app = world.frontmost_app().map(|a| a.name);
            (world.insert(&request), app)
        });
        match done.await {
            Ok((Inserted::Pasted, app)) => (Delivery::Pasted, app, None),
            Ok((Inserted::Typed, app)) => (Delivery::Typed, app, None),
            Ok((Inserted::Copied(None), _)) => (Delivery::Copied, None, None),
            Ok((Inserted::Copied(Some(kind)), app)) => {
                (Delivery::Copied, app, Some(text::copied_because(kind)))
            }
            Err(_) => (Delivery::Nowhere, None, Some(broken())),
        }
    }

    async fn undo_insert(&self) -> bool {
        let world = self.world.clone();
        spawn_blocking(move || world.undo_insert()).await.unwrap_or(false)
    }

    fn put_into_note(&self, take: &Take, text: &str) -> Result<(), Problem> {
        let id = take.note_id().unwrap_or_default();
        let note = notes::append(&self.store, &id, text).map_err(store_problem)?;
        if note.id != id {
            take.row.lock().dictation.note_id = Some(note.id.clone());
            (self.tell)(Event::NoteReady { take: take.id, note_id: note.id.clone() });
        }
        self.world.note_written(&note);
        self.world.changed(Changed::Notes);
        Ok(())
    }

    // ───────────────────────────── Saving ─────────────────────────────

    /// The row is complete: save it, or let go of it when nothing may be kept.
    fn close(&self, take: &Take, written: Written) -> End {
        let retention = &take.settings.privacy;
        let id = take.dictation_id();
        let mut problem = written.problem;
        {
            let mut row = take.row.lock();
            if take.target != Target::Nowhere || !take.had_text {
                row.dictation.delivery = written.delivery.unwrap_or(Delivery::Nowhere);
            }
            if take.keep && retention.audio == AudioRetention::UntilWritten {
                self.remove_audio(&id);
                row.dictation.has_audio = false;
            }
        }
        if let Some(e) = self.save(take) {
            problem = problem.or(Some(e));
        }
        if take.target == Target::Note {
            self.save_note_recording(take);
        }
        if take.keep && retention.history == HistoryRetention::Nothing {
            // The recording of a note belongs to the note.
            self.erase_row(take, take.target == Target::Note);
        }
        let row = take.row.lock().dictation.clone();
        End {
            kind: if row.delivery == Delivery::Copied { EndKind::Copied } else { EndKind::Written },
            dictation_id: (take.keep && retention.history != HistoryRetention::Nothing).then_some(id),
            words: row.words,
            app_name: written.app_name,
            note_id: row.note_id,
            text: (take.mode == SessionMode::Practice).then_some(row.text),
            problem,
        }
    }

    /// Keeps the row and says what went wrong. The recording can be heard again.
    fn fail(&self, take: &Arc<Take>, problem: Problem, samples: Samples) -> End {
        let id = take.dictation_id();
        if !take.had_text {
            let written = std::mem::take(&mut *take.written.lock());
            let mut row = take.row.lock();
            if !written.pieces.is_empty() {
                let whole = text::join(&written.pieces);
                text::fill(&mut row, whole, &written.engine, take.settings.speech.place, written.guard);
                row.dictation.delivery = written.delivery.unwrap_or(Delivery::Nowhere);
            }
            row.dictation.status = DictationStatus::Failed;
            row.dictation.problem = Some(problem.clone());
            drop(row);
            self.save(take);
        }
        let can_retry = take.mode != SessionMode::Practice && problem.kind != ProblemKind::NothingSelected;
        if !take.keep && can_retry {
            *self.unsaved.lock() = Some((take.clone(), samples));
        }
        End {
            kind: EndKind::Failed,
            dictation_id: can_retry.then_some(id),
            note_id: take.note_id(),
            problem: Some(problem),
            ..End::default()
        }
    }

    /// Writes the row as it is now. Says so when the disk refuses.
    pub fn save(&self, take: &Take) -> Option<Problem> {
        if !take.keep {
            return None;
        }
        let row = take.row.lock().clone();
        let announce = !matches!(row.dictation.status, DictationStatus::Pending | DictationStatus::Cancelled);
        let result = self.store.put_dictation(&row);
        take.saved.fetch_or(result.is_ok(), Ordering::AcqRel);
        if announce {
            self.world.changed(Changed::History);
        }
        result.err().map(store_problem)
    }

    fn save_note_recording(&self, take: &Take) {
        let d = take.row.lock().dictation.clone();
        let Some(note_id) = d.note_id else { return };
        let recording = NoteRecording {
            id: d.id,
            created_at: d.created_at,
            duration_ms: d.duration_ms,
            levels: d.levels,
            has_audio: d.has_audio,
            transcript: d.text,
        };
        if let Err(e) = self.store.add_note_recording(&note_id, &recording) {
            log::error!("could not save a note recording: {e}");
        }
        self.world.changed(Changed::Notes);
    }

    fn count_uses(&self, words: &[String], snippets: &[String]) {
        if !words.is_empty() && self.store.count_word_uses(words).is_ok() {
            self.world.changed(Changed::Dictionary);
        }
        if !snippets.is_empty() && self.store.count_snippet_uses(snippets).is_ok() {
            self.world.changed(Changed::Snippets);
        }
    }

    pub fn remove_audio(&self, id: &str) {
        match std::fs::remove_file(self.audio_path(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                log::warn!("could not delete a recording: {e}")
            }
            _ => {}
        }
    }

    fn erase_row(&self, take: &Take, keep_audio: bool) {
        let id = take.dictation_id();
        if take.is_saved() {
            // The sweep erases a finished row at once when no history is wanted. Any other row has
            // no words in it, and it is enough to hide it.
            let swept = self.store.sweep(&take.settings.privacy, now_ms());
            match swept
                .and_then(|gone| self.store.delete_dictations(std::slice::from_ref(&id)).map(|()| gone))
            {
                Ok(gone) => gone.iter().for_each(|id| self.remove_audio(id)),
                Err(e) => log::error!("could not delete a dictation: {e}"),
            }
            self.world.changed(Changed::History);
        }
        if !keep_audio {
            self.remove_audio(&id);
        }
    }

    /// Nothing was said, or it was cancelled for good: leave no trace. What keep-listening
    /// already wrote into an app stays in history, because it is out in the world.
    fn discard(&self, take: &Take) {
        if take.again {
            return;
        }
        let written = std::mem::take(&mut *take.written.lock());
        if !written.pieces.is_empty() && take.target == Target::App {
            let whole = text::join(&written.pieces);
            text::fill(
                &mut take.row.lock(),
                whole,
                &written.engine,
                take.settings.speech.place,
                written.guard.clone(),
            );
            self.close(take, written);
            return;
        }
        if take.keep {
            self.erase_row(take, false);
        }
        let Some(note_id) = take.note_id().filter(|_| *take.made_note.lock()) else { return };
        if self.store.note(&note_id).is_ok_and(|n| n.markdown.trim().is_empty() && n.title.trim().is_empty())
        {
            let _ = self.store.delete_note(&note_id);
            self.world.changed(Changed::Notes);
        }
    }

    /// Cancelled rows are out of the way in history, but Undo needs them.
    pub fn hold(&self, take: &Take, held: bool) {
        if !take.again {
            take.row.lock().dictation.status =
                if held { DictationStatus::Cancelled } else { DictationStatus::Pending };
            self.save(take);
        }
        take.set_gate(if held { Gate::Held } else { Gate::Open });
    }

    /// Writes text that already exists into the app in front.
    pub async fn paste(&self, text: Option<String>) {
        let Some(text) = text.filter(|t| !t.is_empty()) else {
            let nothing =
                problem(ProblemKind::Unknown, "There is nothing to paste yet. Dictate something first.");
            return (self.tell)(Event::Say {
                end: End { kind: EndKind::Failed, problem: Some(nothing), ..End::default() },
            });
        };
        let words = cleanup::count_words(&text);
        let (delivery, app_name, problem) = self.insert(&self.world.settings(), text, false).await;
        let kind = match delivery {
            Delivery::Copied => EndKind::Copied,
            // The text itself is the answer.
            _ if problem.is_none() => return,
            _ => EndKind::Failed,
        };
        (self.tell)(Event::Say { end: End { kind, words, app_name, problem, ..End::default() } });
    }

    // ───────────────────────────── Again ─────────────────────────────

    /// Rebuilds a take from its row, with today's settings.
    pub fn take_again(
        &self,
        id: &str,
        take_id: u64,
        into_app: bool,
    ) -> Result<(Arc<Take>, Option<Samples>), Problem> {
        let unsaved = self.unsaved.lock().clone().filter(|(take, _)| take.dictation_id() == id);
        let (mut row, samples, keep) = match unsaved {
            Some((take, samples)) => (take.row.lock().clone(), Some(samples), false),
            None => (self.store.dictation(id).map_err(store_problem)?, None, true),
        };
        if samples.is_none() && !self.audio_path(id).exists() {
            return Err(problem(
                ProblemKind::Unknown,
                "The recording is no longer there, so it cannot be heard again.",
            ));
        }
        let edits = row.dictation.style_id.as_deref() == Some(EDIT_STYLE);
        let unfinished = row.dictation.status != DictationStatus::Done;
        let (mode, target) = match () {
            _ if edits => (SessionMode::Edit, if into_app { Target::App } else { Target::Nowhere }),
            // A note that already has the words must not get them twice.
            _ if row.dictation.note_id.is_some() && unfinished => (SessionMode::Note, Target::Note),
            // Neither must an app that already has the first pieces.
            _ if into_app && row.dictation.text.is_empty() => (SessionMode::HandsFree, Target::App),
            _ => (SessionMode::HandsFree, Target::Nowhere),
        };
        let settings = self.world.settings();
        let mut style = self.style_for(row.dictation.app.as_ref());
        row.dictation.strength = style.strength;
        row.dictation.has_audio = samples.is_none();
        if edits {
            style.id = EDIT_STYLE.into();
        }
        row.dictation.style_id = Some(style.id.clone());
        let selected: String =
            row.marks.iter().filter(|m| m.kind != MarkKind::Added).map(|m| m.text.as_str()).collect();
        let take = Take::new(take_id, mode, target, settings, style, keep, true, row);
        if edits {
            take.set_selection(Some(selected));
        }
        Ok((Arc::new(take), samples))
    }

    /// Hears a saved recording again without writing into any app.
    pub async fn retry_quietly(&self, id: &str) -> Result<DictationDetail, Problem> {
        let (take, samples) = self.take_again(id, 0, false)?;
        let heard = self.hear_again(&take, samples).await;
        self.result_of(&take, self.finish(&take, Some(heard)).await.as_ref())
    }

    pub fn result_of(&self, take: &Take, end: Option<&End>) -> Result<DictationDetail, Problem> {
        match end {
            Some(End { kind: EndKind::Written | EndKind::Copied, .. }) => Ok(take.row.lock().clone()),
            Some(End { problem: Some(problem), .. }) => Err(problem.clone()),
            _ => Err(no_words()),
        }
    }

    /// Recordings a crash left without words. Their text is saved, never pasted.
    pub async fn recover(&self, pending: Vec<Dictation>) {
        for row in pending {
            let (take, samples) = match self.take_again(&row.id, 0, false) {
                Ok(found) => found,
                Err(_) if !self.audio_path(&row.id).exists() => {
                    // The crash came before the first sound was on disk.
                    let _ = self.store.delete_dictations(&[row.id]);
                    continue;
                }
                Err(_) => continue,
            };
            let heard = self.hear_again(&take, samples).await;
            let end = self.finish(&take, Some(heard)).await;
            if end.is_none_or(|e| e.kind == EndKind::NothingHeard) {
                self.erase_row(&take, false);
            }
            self.world.changed(Changed::History);
        }
    }

    /// A row for a take that is about to record.
    pub fn new_row(
        &self,
        at: i64,
        app: Option<AppRef>,
        style: &Style,
        settings: &Settings,
        note_id: Option<String>,
    ) -> DictationDetail {
        let mut row = blank_row(new_id(), at, app, style, settings);
        row.dictation.note_id = note_id;
        row
    }
}

/// A stuck engine must not hold up the next dictation for ever. Generous, because a slow
/// computer with a large model is slow, not stuck.
async fn patiently(
    take: &Take,
    work: impl std::future::Future<Output = Result<Transcript, Problem>>,
) -> Result<Transcript, Problem> {
    let spoken = Duration::from_millis(take.row.lock().dictation.duration_ms.into());
    tokio::time::timeout(Duration::from_secs(120) + spoken * 4, work).await.unwrap_or_else(|_| {
        Err(problem(
            ProblemKind::TimedOut,
            "The voice model took too long. The recording is safe, so you can try again.",
        ))
    })
}

/// Replacing a selected line must not eat the line break after it.
fn with_same_edges(selected: &str, answer: &str) -> String {
    let start = &selected[..selected.len() - selected.trim_start().len()];
    let end = &selected[selected.trim_end().len()..];
    format!("{start}{}{end}", answer.trim())
}

pub fn nothing_selected() -> Problem {
    problem(
        ProblemKind::NothingSelected,
        "No text is selected. Select some text first, then say what to change.",
    )
}

fn sound_missing(ms: u32) -> Problem {
    let much = match ms.div_ceil(1000) {
        1 => "About a second is missing.".to_string(),
        seconds => format!("About {seconds} seconds are missing."),
    };
    problem(ProblemKind::Unknown, format!("Your computer was too busy to hear everything. {much}"))
}

fn no_words() -> Problem {
    problem(ProblemKind::Unknown, "Talx heard no words, but it kept the recording.")
}

/// A fault of ours. The recording is on disk by then.
pub fn broken() -> Problem {
    problem(ProblemKind::Unknown, "Something went wrong inside Talx. Try again.")
}

pub fn store_problem(e: talx_core::store::StoreError) -> Problem {
    use talx_core::store::StoreError;
    log::error!("store: {e}");
    match e {
        StoreError::NotFound => problem(ProblemKind::Unknown, "This entry is no longer there."),
        StoreError::Invalid(why) => problem(ProblemKind::Unknown, why),
        e if e.to_string().contains("full") => problem(
            ProblemKind::StorageFull,
            "The disk is full, so Talx could not save this. Free some space and try again.",
        ),
        _ => problem(ProblemKind::Unknown, "Talx could not save this. Try again."),
    }
}

#[cfg(test)]
mod tests {
    use super::with_same_edges;

    #[test]
    fn an_edit_keeps_the_white_space_around_the_selection() {
        assert_eq!(with_same_edges("  a line\n", "Better.\n\n"), "  Better.\n");
        assert_eq!(with_same_edges("word", " Better "), "Better");
    }
}
