//! One recording and everything known about it.

use super::machine::TakeId;
use super::text::Piece;
use super::world::Samples;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use talx_core::*;
use talx_engine::Transcript;
use tokio::sync::watch;

/// Marks a history row whose words were an instruction for selected text.
pub const EDIT_STYLE: &str = "edit";

/// Whether the work after a recording may go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Open,
    /// Cancelled, but Undo still works.
    Held,
    Dropped,
}

/// Where the text goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    App,
    Note,
    /// Only into history, or nowhere at all in practice.
    Nowhere,
}

/// Why the work on a take ended without a result.
#[derive(Debug)]
pub enum Stop {
    /// Cancelled for good.
    Dropped,
    Failed(Problem),
}

impl From<Problem> for Stop {
    fn from(problem: Problem) -> Self {
        Stop::Failed(problem)
    }
}

/// What the engine made of a take. The samples stay around because a private recording exists
/// nowhere else.
pub struct HeardTake {
    pub words: Result<Transcript, Problem>,
    pub samples: Samples,
}

/// Pieces written so far. An ordinary dictation has one.
#[derive(Clone, Debug, Default)]
pub struct Written {
    pub pieces: Vec<Piece>,
    pub engine: Transcript,
    pub guard: Option<String>,
    pub delivery: Option<Delivery>,
    pub app_name: Option<String>,
    pub problem: Option<Problem>,
    /// Something happened besides text, such as "press enter".
    pub acted: bool,
}

pub struct Take {
    pub id: TakeId,
    pub mode: SessionMode,
    pub target: Target,
    /// As they were when the recording began.
    pub settings: Arc<Settings>,
    pub style: Style,
    /// False for private apps, private mode and practice: no row and no file.
    pub keep: bool,
    /// A saved recording heard a second time: whatever happens, its row stays.
    pub again: bool,
    /// The row already had good text, which a failed second try must not harm.
    pub had_text: bool,
    pub row: Mutex<DictationDetail>,
    pub written: Mutex<Written>,
    /// Pieces heard while recording goes on, not written yet.
    waiting: Mutex<VecDeque<Transcript>>,
    /// The row is in the database.
    pub saved: AtomicBool,
    /// The note was made for this recording, so it goes when nothing was said.
    pub made_note: Mutex<bool>,
    gate: watch::Sender<Gate>,
    /// Outer `None` until the selection has been read.
    selection: watch::Sender<Option<Option<String>>>,
}

impl Take {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: TakeId,
        mode: SessionMode,
        target: Target,
        settings: Arc<Settings>,
        style: Style,
        keep: bool,
        again: bool,
        row: DictationDetail,
    ) -> Self {
        let had_text = row.dictation.status == DictationStatus::Done;
        Self {
            id,
            mode,
            target,
            settings,
            style,
            keep,
            again,
            had_text,
            row: Mutex::new(row),
            written: Mutex::default(),
            waiting: Mutex::default(),
            saved: AtomicBool::new(again && keep),
            made_note: Mutex::new(false),
            gate: watch::channel(Gate::Open).0,
            selection: watch::channel(None).0,
        }
    }

    pub fn dictation_id(&self) -> String {
        self.row.lock().dictation.id.clone()
    }

    pub fn note_id(&self) -> Option<String> {
        self.row.lock().dictation.note_id.clone()
    }

    pub fn is_saved(&self) -> bool {
        self.saved.load(Ordering::Acquire)
    }

    /// Not silence, so somebody may have talked even when the voice model found no words. Such a
    /// recording is kept. Practice keeps nothing.
    pub fn had_sound(&self) -> bool {
        self.mode != SessionMode::Practice && had_sound(&self.row.lock().dictation.levels)
    }

    pub fn add_piece(&self, words: Transcript) {
        self.waiting.lock().push_back(words);
    }

    pub fn next_piece(&self) -> Option<Transcript> {
        self.waiting.lock().pop_front()
    }

    pub fn set_gate(&self, gate: Gate) {
        self.gate.send_replace(gate);
    }

    pub fn is_dropped(&self) -> bool {
        *self.gate.borrow() == Gate::Dropped
    }

    /// Waits while the take is held back; ends the work when it was dropped.
    pub async fn go_on(&self) -> Result<(), Stop> {
        let mut gate = self.gate.subscribe();
        match gate.wait_for(|g| *g != Gate::Held).await.map(|g| *g) {
            Ok(Gate::Open) => Ok(()),
            _ => Err(Stop::Dropped),
        }
    }

    pub fn set_selection(&self, text: Option<String>) {
        self.selection.send_replace(Some(text.filter(|t| !t.trim().is_empty())));
    }

    /// The text an edit works on. Reading it goes through the other app, which may be slow.
    pub async fn selection(&self) -> Option<String> {
        let mut selection = self.selection.subscribe();
        let wait = tokio::time::timeout(Duration::from_secs(5), selection.wait_for(Option::is_some));
        let text = wait.await.ok()?.ok()?.clone();
        text.flatten()
    }
}

/// Two seconds in all as loud as a quiet voice. A click or a cough is shorter.
fn had_sound(levels: &[u8]) -> bool {
    /// About -42 dB; a quiet room is around -60.
    const VOICE: u8 = 90;
    const ENOUGH: usize = 2 * 20;
    levels.iter().filter(|&&level| level >= VOICE).count() >= ENOUGH
}

/// The row as it looks before a word is known.
pub fn blank_row(
    id: String,
    created_at: i64,
    app: Option<AppRef>,
    style: &Style,
    settings: &Settings,
) -> DictationDetail {
    DictationDetail {
        dictation: Dictation {
            id,
            created_at,
            duration_ms: 0,
            raw: String::new(),
            text: String::new(),
            words: 0,
            status: DictationStatus::Pending,
            problem: None,
            app,
            style_id: Some(style.id.clone()),
            strength: style.strength,
            engine: String::new(),
            engine_place: settings.speech.place,
            language: None,
            delivery: Delivery::Nowhere,
            levels: vec![],
            has_audio: false,
            note_id: None,
        },
        marks: vec![],
        changes: vec![],
        guard: None,
    }
}

/// Used when the database cannot say how an app wants its text.
pub fn plain_style() -> Style {
    Style {
        id: String::new(),
        name: String::new(),
        built_in: true,
        strength: Strength::Light,
        apps: vec![],
        instructions: String::new(),
        drop_final_stop: false,
        lower_case: false,
        press_enter: false,
    }
}

#[cfg(test)]
mod tests {
    use super::had_sound;

    #[test]
    fn a_recording_with_a_voice_in_it_is_not_taken_for_silence() {
        let (quiet, voice) = ([30u8; 200], [140u8; 20]);
        assert!(!had_sound(&[]));
        assert!(!had_sound(&quiet), "ten seconds of a quiet room");
        assert!(!had_sound(&[&quiet[..], &voice].concat()), "a cough");
        assert!(had_sound(&[&voice[..], &quiet, &voice].concat()), "words with a pause between them");
    }
}
