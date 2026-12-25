//! What a dictation may do next. Pure: events and the time go in, the new [`SessionState`] and a
//! list of [`Effect`]s come out. No threads, no audio, no windows, so every rule can be tested.
//!
//! Words used here: a *take* is one recording, from opening the microphone until its text is
//! written. At most one take records at a time, while older ones may still be on their way.

use std::collections::VecDeque;
use talx_core::{LiveWords, Problem, ProblemKind, SessionMode, SessionPhase, SessionState};
use talx_engine::sounds::Sound;

/// What a shortcut can ask for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Action {
    Dictate,
    EditSelection,
    PasteLast,
    QuickNote,
    Cancel,
}

impl Action {
    /// The kind of recording this shortcut starts, and whether letting go of the key ends it.
    fn recording(self) -> Option<(SessionMode, bool)> {
        match self {
            Action::Dictate => Some((SessionMode::Hold, true)),
            Action::EditSelection => Some((SessionMode::Edit, true)),
            Action::QuickNote => Some((SessionMode::Note, false)),
            Action::PasteLast | Action::Cancel => None,
        }
    }
}

/// Number of one recording within this run of the app.
pub type TakeId = u64;

/// Released sooner than this, the key press was a tap: keep listening hands-free.
pub const TAP_MS: i64 = 300;
/// How long a cancelled recording can be brought back.
pub const UNDO_MS: i64 = 8_000;
/// A capture that is neither confirmed nor dropped is forgotten, so a lost key event can never
/// leave the microphone open.
const ARMED_LIMIT_MS: i64 = 3_000;
const LONG_RECORDING_MS: i64 = 60 * 60 * 1000;
/// When words take longer than this, a sound says they have arrived.
const SLOW_MS: i64 = 2_000;

const WRITTEN_MS: i64 = 1_600;
const COPIED_MS: i64 = 8_000;
const NOTHING_HEARD_MS: i64 = 5_000;
const FAILED_MS: i64 = 20_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    // Shortcuts.
    Armed(Action),
    Dropped(Action),
    Pressed(Action),
    Released(Action),
    // The interface, the tray, the command line.
    Start {
        mode: SessionMode,
        note_id: Option<String>,
    },
    Toggle(SessionMode),
    Stop,
    Cancel,
    UndoCancel,
    Pause(bool),
    Dismiss,
    /// A failed recording is being heard again from the pill, to be written into the app.
    Again {
        take: TakeId,
        mode: SessionMode,
        note_id: Option<String>,
    },
    // The recording.
    /// The first real sound.
    Live {
        take: TakeId,
    },
    /// Something is wrong, but the recording goes on: silence from the microphone, a full disk.
    Trouble {
        take: TakeId,
        problem: Problem,
    },
    /// The microphone went away; what was said so far is safe.
    Lost {
        take: TakeId,
        problem: Problem,
    },
    /// The take cannot go on and has nothing worth keeping: no microphone, nothing selected.
    Refused {
        take: TakeId,
        problem: Problem,
    },
    Words {
        take: TakeId,
        words: LiveWords,
    },
    /// Nobody has spoken for `ms`. `limit_ms` of 0 means never stop because of it.
    Quiet {
        take: TakeId,
        ms: u32,
        limit_ms: u32,
    },
    /// "Stop listening" was said.
    StopAsked {
        take: TakeId,
    },
    /// The note this take writes into, when it was made for it.
    NoteReady {
        take: TakeId,
        note_id: String,
    },
    /// Keep-listening mode wrote a piece. `words` counts everything so far.
    Piece {
        take: TakeId,
        words: u32,
        app_name: Option<String>,
        problem: Option<Problem>,
    },
    // The work after a recording.
    Tidying {
        take: TakeId,
    },
    Done {
        take: TakeId,
        end: End,
    },
    /// Something worth saying that belongs to no recording, such as "nothing to paste yet".
    Say {
        end: End,
    },
    /// Time went by.
    Tick,
}

/// How a take ended.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct End {
    pub kind: EndKind,
    pub dictation_id: Option<String>,
    pub words: u32,
    pub app_name: Option<String>,
    pub note_id: Option<String>,
    /// Practice only: nothing is saved, so the text travels with the state.
    pub text: Option<String>,
    pub problem: Option<Problem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum EndKind {
    Written,
    Copied,
    #[default]
    NothingHeard,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Start capturing. Nothing is shown and nothing is saved yet.
    Open {
        take: TakeId,
        mode: SessionMode,
        note_id: Option<String>,
    },
    /// The capture counts: save the row, read the selection, silence other sound.
    Reveal {
        take: TakeId,
    },
    /// Throw the take away with everything it left behind.
    Forget {
        take: TakeId,
    },
    Pause {
        take: TakeId,
        paused: bool,
    },
    /// Stop capturing and turn what was said into text.
    Finish {
        take: TakeId,
    },
    /// Stop capturing, or stop short of writing, and wait for `Resume` or `Forget`.
    Hold {
        take: TakeId,
    },
    Resume {
        take: TakeId,
    },
    PasteLast,
    Play(Sound),
}

#[derive(Debug)]
struct Take {
    id: TakeId,
    mode: SessionMode,
    note_id: Option<String>,
    /// The shortcut that started it.
    action: Option<Action>,
    began_at: i64,
    /// The key is down and letting go decides what happens.
    held: bool,
    /// Captured ahead of time by a single-key trigger; it may still turn out to be typing.
    armed: bool,
    live_at: Option<i64>,
    /// Said at the end of the take, unless something worse happens.
    problem: Option<Problem>,
}

#[derive(Debug)]
struct Finishing {
    id: TakeId,
    mode: SessionMode,
    note_id: Option<String>,
    stopped_at: i64,
    tidying: bool,
    problem: Option<Problem>,
}

#[derive(Debug, Default)]
pub struct Machine {
    state: SessionState,
    last_take: TakeId,
    current: Option<Take>,
    finishing: Vec<Finishing>,
    /// Cancelled, and until when it can be brought back.
    cancelled: Option<(Finishing, i64)>,
    /// The take the state is about.
    shown: Option<TakeId>,
    hide_at: Option<i64>,
    warn_at: Option<i64>,
    /// Bad news about an older take, kept until the newer one is out of the way.
    later: VecDeque<SessionState>,
}

impl Machine {
    pub fn state(&self) -> &SessionState {
        &self.state
    }

    /// The next moment [`Event::Tick`] has something to do.
    pub fn next_wake(&self) -> Option<i64> {
        let armed = self.current.as_ref().filter(|t| t.armed).map(|t| t.began_at + ARMED_LIMIT_MS);
        let undo = self.cancelled.as_ref().map(|(_, until)| *until);
        [self.hide_at, self.warn_at, armed, undo].into_iter().flatten().min()
    }

    /// Reserves a number for a take that starts outside of the machine (see [`Event::Again`]).
    pub fn next_take(&mut self) -> TakeId {
        self.last_take += 1;
        self.last_take
    }

    pub fn handle(&mut self, now: i64, event: Event) -> Vec<Effect> {
        let mut fx = Vec::new();
        match event {
            Event::Armed(action) => {
                if let (None, Some((mode, held))) = (&self.current, action.recording()) {
                    self.open(now, mode, None, Some(action), held, true, &mut fx);
                }
            }
            Event::Dropped(action) => {
                if self.current.as_ref().is_some_and(|t| t.armed && t.action == Some(action)) {
                    self.forget_current(&mut fx);
                }
            }
            Event::Pressed(Action::Cancel) | Event::Cancel => self.cancel(now, &mut fx),
            Event::Pressed(Action::PasteLast) => fx.push(Effect::PasteLast),
            Event::Pressed(action) => self.pressed(now, action, &mut fx),
            Event::Released(action) => self.released(now, action, &mut fx),
            Event::Start { mode, note_id } => {
                if !self.is_recording() {
                    self.begin(now, mode, note_id, None, false, &mut fx);
                }
            }
            Event::Toggle(mode) => {
                if self.is_recording() {
                    self.stop(now, &mut fx);
                } else {
                    self.begin(now, mode, None, None, false, &mut fx);
                }
            }
            Event::Stop => {
                if self.is_recording() {
                    self.stop(now, &mut fx);
                }
            }
            Event::UndoCancel => {
                if let Some((take, until)) = self.cancelled.take() {
                    if now < until {
                        fx.push(Effect::Resume { take: take.id });
                        self.show_finishing(&take);
                        self.finishing.push(Finishing { stopped_at: now, ..take });
                    } else {
                        fx.push(Effect::Forget { take: take.id });
                        self.rest(now);
                    }
                }
            }
            Event::Pause(paused) => self.pause(paused, &mut fx),
            Event::Dismiss => {
                use SessionPhase::*;
                if matches!(self.state.phase, Written | Copied | NothingHeard | Failed) {
                    self.rest(now);
                } else if self.state.phase == Cancelled {
                    self.forget_cancelled(&mut fx);
                    self.rest(now);
                }
            }
            Event::Again { take, mode, note_id } => {
                let again =
                    Finishing { id: take, mode, note_id, stopped_at: now, tidying: false, problem: None };
                if !self.is_recording() {
                    self.show_finishing(&again);
                }
                self.finishing.push(again);
            }
            Event::Live { take } => self.live(now, take, &mut fx),
            Event::Trouble { take, problem } => {
                if self.shows_recording(take) {
                    self.state.problem = Some(problem);
                }
            }
            Event::Lost { take, problem } => {
                let Some(current) = self.current.as_mut().filter(|t| t.id == take) else { return fx };
                if current.armed {
                    // Nobody asked for it yet. The same problem returns if the key press counts.
                    self.forget_current(&mut fx);
                } else {
                    current.problem = Some(problem);
                    self.stop(now, &mut fx);
                }
            }
            Event::Refused { take, problem } => {
                let Some(current) = self.current.as_mut().filter(|t| t.id == take) else { return fx };
                if current.armed {
                    current.problem = Some(problem);
                } else {
                    self.refuse(now, problem, &mut fx);
                }
            }
            Event::Words { take, words } => {
                if self.shows_recording(take) {
                    self.state.live = Some(words);
                    if self.state.problem.as_ref().is_some_and(|p| p.kind == ProblemKind::MicrophoneSilent) {
                        self.state.problem = None;
                    }
                }
            }
            Event::Quiet { take, ms, limit_ms } => {
                let hands_free =
                    self.current.as_ref().is_some_and(|t| t.id == take && t.mode == SessionMode::HandsFree);
                if hands_free && limit_ms > 0 && ms >= limit_ms {
                    self.stop(now, &mut fx);
                }
            }
            Event::StopAsked { take } => {
                if self.shows_recording(take) {
                    self.stop(now, &mut fx);
                }
            }
            Event::NoteReady { take, note_id } => {
                if let Some(t) = self.current.as_mut().filter(|t| t.id == take) {
                    t.note_id = Some(note_id.clone());
                }
                if let Some(f) = self.finishing.iter_mut().find(|f| f.id == take) {
                    f.note_id = Some(note_id.clone());
                }
                if self.shown == Some(take) {
                    self.state.note_id = Some(note_id);
                }
            }
            Event::Piece { take, words, app_name, problem } => {
                if self.shows_recording(take) {
                    self.state.words = Some(words);
                    self.state.app_name = app_name;
                    self.state.problem = problem;
                    self.state.live = None;
                }
            }
            Event::Tidying { take } => {
                if let Some(f) = self.finishing.iter_mut().find(|f| f.id == take) {
                    f.tidying = true;
                    if self.shown == Some(take) {
                        self.state.phase = SessionPhase::Tidying;
                    }
                }
            }
            Event::Done { take, end } => self.done(now, take, end, &mut fx),
            Event::Say { end } => {
                let busy = self.current.is_some() || self.cancelled.is_some() || !self.finishing.is_empty();
                if !busy {
                    self.shown = None;
                    if end.problem.is_some() {
                        fx.push(Effect::Play(Sound::Problem));
                    }
                    self.present(now, ended(SessionMode::HandsFree, end, None));
                }
            }
            Event::Tick => self.tick(now, &mut fx),
        }
        fx
    }

    /// Something the user can see is being recorded.
    fn is_recording(&self) -> bool {
        self.current.as_ref().is_some_and(|t| !t.armed)
    }

    fn shows_recording(&self, take: TakeId) -> bool {
        self.current.as_ref().is_some_and(|t| t.id == take && !t.armed)
    }

    fn pressed(&mut self, now: i64, action: Action, fx: &mut Vec<Effect>) {
        let Some((mode, held)) = action.recording() else { return };
        match &self.current {
            Some(t) if t.armed && t.action == Some(action) => self.reveal(now, fx),
            // Some other key was only armed: this one is real.
            Some(t) if t.armed => {
                self.forget_current(fx);
                self.begin(now, mode, None, Some(action), held, fx);
            }
            // The system repeats a key that is held down.
            Some(t) if t.held => {}
            Some(_) => self.stop(now, fx),
            None => self.begin(now, mode, None, Some(action), held, fx),
        }
    }

    fn released(&mut self, now: i64, action: Action, fx: &mut Vec<Effect>) {
        let Some(take) = self.current.as_mut().filter(|t| t.held && !t.armed && t.action == Some(action))
        else {
            return;
        };
        if now - take.began_at >= TAP_MS {
            return self.stop(now, fx);
        }
        take.held = false;
        if take.mode == SessionMode::Hold {
            take.mode = SessionMode::HandsFree;
            self.state.mode = SessionMode::HandsFree;
        }
    }

    fn begin(
        &mut self,
        now: i64,
        mode: SessionMode,
        note_id: Option<String>,
        action: Option<Action>,
        held: bool,
        fx: &mut Vec<Effect>,
    ) {
        if self.current.is_some() {
            self.forget_current(fx);
        }
        self.open(now, mode, note_id, action, held, false, fx);
        self.reveal(now, fx);
    }

    #[allow(clippy::too_many_arguments)]
    fn open(
        &mut self,
        now: i64,
        mode: SessionMode,
        note_id: Option<String>,
        action: Option<Action>,
        held: bool,
        armed: bool,
        fx: &mut Vec<Effect>,
    ) {
        let id = self.next_take();
        self.current = Some(Take {
            id,
            mode,
            note_id: note_id.clone(),
            action,
            began_at: now,
            held,
            armed,
            live_at: None,
            problem: None,
        });
        fx.push(Effect::Open { take: id, mode, note_id });
    }

    fn reveal(&mut self, now: i64, fx: &mut Vec<Effect>) {
        // From here on Undo would bring back the wrong recording.
        self.forget_cancelled(fx);
        let Some(take) = self.current.as_mut() else { return };
        take.armed = false;
        self.state = SessionState {
            phase: SessionPhase::Starting,
            mode: take.mode,
            note_id: take.note_id.clone(),
            ..SessionState::default()
        };
        self.shown = Some(take.id);
        self.hide_at = None;
        let (id, live, problem) = (take.id, take.live_at.is_some(), take.problem.take());
        if let Some(problem) = problem {
            return self.refuse(now, problem, fx);
        }
        fx.push(Effect::Reveal { take: id });
        if live {
            self.live(now, id, fx);
        }
    }

    fn live(&mut self, now: i64, id: TakeId, fx: &mut Vec<Effect>) {
        let Some(take) = self.current.as_mut().filter(|t| t.id == id) else { return };
        let live_at = *take.live_at.get_or_insert(now);
        if take.armed || self.state.phase != SessionPhase::Starting {
            return;
        }
        self.state.phase = SessionPhase::Listening;
        self.state.started_at = Some(live_at);
        self.state.problem = None;
        if matches!(take.mode, SessionMode::Hold | SessionMode::HandsFree | SessionMode::Edit) {
            self.warn_at = Some(live_at + LONG_RECORDING_MS);
        }
        fx.push(Effect::Play(Sound::Start));
    }

    fn pause(&mut self, paused: bool, fx: &mut Vec<Effect>) {
        let Some(take) = self.current.as_ref().filter(|t| t.mode == SessionMode::Note) else { return };
        let (from, to) = if paused {
            (SessionPhase::Listening, SessionPhase::Paused)
        } else {
            (SessionPhase::Paused, SessionPhase::Listening)
        };
        if self.state.phase == from {
            self.state.phase = to;
            fx.push(Effect::Pause { take: take.id, paused });
        }
    }

    fn stop(&mut self, now: i64, fx: &mut Vec<Effect>) {
        let Some(take) = self.current.take() else { return };
        self.warn_at = None;
        let finishing = Finishing {
            id: take.id,
            mode: take.mode,
            note_id: take.note_id,
            stopped_at: now,
            tidying: false,
            problem: take.problem,
        };
        fx.push(Effect::Finish { take: take.id });
        fx.push(Effect::Play(Sound::Stop));
        self.show_finishing(&finishing);
        self.finishing.push(finishing);
    }

    fn cancel(&mut self, now: i64, fx: &mut Vec<Effect>) {
        let cancelled = if self.is_recording() {
            let Some(take) = self.current.take() else { return };
            self.warn_at = None;
            Finishing {
                id: take.id,
                mode: take.mode,
                note_id: take.note_id,
                stopped_at: now,
                tidying: false,
                problem: take.problem,
            }
        } else {
            let Some(at) = self.finishing.iter().position(|f| self.shown == Some(f.id)) else { return };
            self.finishing.remove(at)
        };
        self.forget_cancelled(fx);
        if cancelled.mode == SessionMode::Practice {
            fx.push(Effect::Forget { take: cancelled.id });
            return self.rest(now);
        }
        fx.push(Effect::Hold { take: cancelled.id });
        let until = now + UNDO_MS;
        self.state = SessionState {
            phase: SessionPhase::Cancelled,
            mode: cancelled.mode,
            note_id: cancelled.note_id.clone(),
            undo_until: Some(until),
            ..SessionState::default()
        };
        self.shown = Some(cancelled.id);
        self.hide_at = None;
        self.cancelled = Some((cancelled, until));
    }

    fn refuse(&mut self, now: i64, problem: Problem, fx: &mut Vec<Effect>) {
        let mode = self.state.mode;
        self.forget_current(fx);
        self.warn_at = None;
        self.state = SessionState {
            phase: SessionPhase::Failed,
            mode,
            problem: Some(problem),
            ..SessionState::default()
        };
        self.hide_at = Some(now + FAILED_MS);
        fx.push(Effect::Play(Sound::Problem));
    }

    fn done(&mut self, now: i64, take: TakeId, end: End, fx: &mut Vec<Effect>) {
        let finished = if let Some(at) = self.finishing.iter().position(|f| f.id == take) {
            self.finishing.remove(at)
        } else if self.cancelled.as_ref().is_some_and(|(f, _)| f.id == take) {
            // Too late to cancel: the text is already there, so say that.
            match self.cancelled.take() {
                Some((f, _)) => f,
                None => return,
            }
        } else {
            return;
        };

        let state = ended(finished.mode, end, finished.problem);
        if self.shown != Some(take) {
            if state.problem.is_some() {
                self.later.push_back(state);
            }
            return;
        }
        let bad = state.problem.is_some() || state.phase == SessionPhase::NothingHeard;
        if bad {
            fx.push(Effect::Play(Sound::Problem));
        } else if now - finished.stopped_at > SLOW_MS {
            fx.push(Effect::Play(Sound::Written));
        }
        self.present(now, state);
    }

    fn tick(&mut self, now: i64, fx: &mut Vec<Effect>) {
        if self.current.as_ref().is_some_and(|t| t.armed && now >= t.began_at + ARMED_LIMIT_MS) {
            self.forget_current(fx);
        }
        if self.warn_at.is_some_and(|at| now >= at) {
            self.warn_at = None;
            self.state.problem = Some(Problem {
                kind: ProblemKind::Unknown,
                message:
                    "You have been talking for an hour. Talx is still recording, and everything is saved."
                        .into(),
                action: None,
            });
            fx.push(Effect::Play(Sound::Problem));
        }
        if self.cancelled.as_ref().is_some_and(|(_, until)| now >= *until) {
            let was_shown = self.cancelled.as_ref().map(|(f, _)| f.id) == self.shown;
            self.forget_cancelled(fx);
            if was_shown {
                self.rest(now);
            }
        }
        if self.hide_at.is_some_and(|at| now >= at) {
            self.rest(now);
        }
    }

    fn forget_current(&mut self, fx: &mut Vec<Effect>) {
        if let Some(take) = self.current.take() {
            fx.push(Effect::Forget { take: take.id });
        }
    }

    fn forget_cancelled(&mut self, fx: &mut Vec<Effect>) {
        if let Some((take, _)) = self.cancelled.take() {
            fx.push(Effect::Forget { take: take.id });
        }
    }

    /// Nothing more to say about the shown take: show what else is going on, or nothing.
    fn rest(&mut self, now: i64) {
        self.hide_at = None;
        if let Some(state) = self.later.pop_front() {
            self.shown = None;
            return self.present(now, state);
        }
        if let Some(finishing) = self.finishing.pop() {
            self.show_finishing(&finishing);
            self.finishing.push(finishing);
            return;
        }
        self.shown = None;
        self.state = SessionState::default();
    }

    fn present(&mut self, now: i64, state: SessionState) {
        self.hide_at = match state.phase {
            SessionPhase::Written if state.problem.is_none() => Some(now + WRITTEN_MS),
            SessionPhase::Written | SessionPhase::Copied => Some(now + COPIED_MS),
            SessionPhase::NothingHeard => Some(now + NOTHING_HEARD_MS),
            _ => Some(now + FAILED_MS),
        };
        self.state = state;
    }

    fn show_finishing(&mut self, take: &Finishing) {
        self.shown = Some(take.id);
        self.hide_at = None;
        self.state = SessionState {
            phase: if take.tidying { SessionPhase::Tidying } else { SessionPhase::Hearing },
            mode: take.mode,
            note_id: take.note_id.clone(),
            started_at: self.state.started_at,
            live: self.state.live.take(),
            ..SessionState::default()
        };
    }
}

/// The state that tells how a take ended. `earlier` is a problem from the recording itself.
fn ended(mode: SessionMode, end: End, earlier: Option<Problem>) -> SessionState {
    let problem = end.problem.or(earlier);
    let phase = match end.kind {
        EndKind::Written => SessionPhase::Written,
        EndKind::Copied => SessionPhase::Copied,
        // "Nothing heard" would hide that the microphone went away.
        EndKind::NothingHeard if problem.is_some() => SessionPhase::Failed,
        EndKind::NothingHeard => SessionPhase::NothingHeard,
        EndKind::Failed => SessionPhase::Failed,
    };
    SessionState {
        phase,
        mode,
        live: end.text.map(|settled| LiveWords { settled, moving: String::new() }),
        dictation_id: end.dictation_id,
        words: Some(end.words),
        app_name: end.app_name,
        note_id: end.note_id,
        problem,
        ..SessionState::default()
    }
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
