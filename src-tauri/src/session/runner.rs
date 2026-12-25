//! Carries out what the machine decides. One thread owns all recordings; slow work goes elsewhere
//! and reports back as events, so a key press is never kept waiting.

use super::desk::{nothing_selected, Desk, SharedEar};
use super::machine::{Effect, Event, Machine, TakeId};
use super::queue::Queue;
use super::take::{Gate, Take, Target, EDIT_STYLE};
use super::world::{Mic, World};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;
use talx_core::*;
use talx_engine::audio::Captured;
use talx_engine::listen::Heard;
use talx_engine::problem;
use talx_engine::sounds::Sound;
use tokio::runtime::Handle;
use tokio::sync::oneshot;

pub enum Msg {
    /// Carries the time it happened, so a busy thread cannot turn a tap into a long press.
    Event { at: i64, event: Event },
    /// Hear a failed recording again and write it into the app in front.
    Again { at: i64, id: String, answer: oneshot::Sender<Result<DictationDetail, Problem>> },
}

struct Running {
    take: Arc<Take>,
    /// `None` once it was told to stop.
    mic: Option<Box<dyn Mic>>,
    ear: SharedEar,
}

pub struct Runner {
    machine: Machine,
    takes: HashMap<TakeId, Running>,
    desk: Arc<Desk>,
    queue: Queue,
    runtime: Handle,
    /// What everybody else sees.
    state: Arc<Mutex<SessionState>>,
    /// The take that may move the level meter; 0 for none.
    metered: Arc<AtomicU64>,
    others: Sender<bool>,
    muted: bool,
}

impl Runner {
    pub fn new(desk: Arc<Desk>, queue: Queue, runtime: Handle, state: Arc<Mutex<SessionState>>) -> Self {
        Self {
            machine: Machine::default(),
            takes: HashMap::new(),
            others: silencer(desk.world.clone()),
            desk,
            queue,
            runtime,
            state,
            metered: Arc::default(),
            muted: false,
        }
    }

    pub fn run(mut self, inbox: &Receiver<Msg>) {
        loop {
            let message = match self.machine.next_wake() {
                Some(at) => inbox.recv_timeout(Duration::from_millis((at - now_ms()).max(0) as u64)),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match message {
                Ok(Msg::Event { at, event }) => self.step(at, event),
                Ok(Msg::Again { at, id, answer }) => self.again(at, &id, answer),
                Err(RecvTimeoutError::Timeout) => self.step(now_ms(), Event::Tick),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn step(&mut self, at: i64, event: Event) {
        if let Event::Done { take, .. } = &event {
            self.takes.remove(take);
        }
        let before = self.machine.state().clone();
        let effects = self.machine.handle(at, event);
        // First, so the pill answers a key press before the microphone does.
        self.publish(&before);
        for effect in effects {
            self.perform(at, effect);
        }
    }

    fn publish(&self, before: &SessionState) {
        let state = self.machine.state();
        if state == before {
            return;
        }
        *self.state.lock() = state.clone();
        if state.phase != SessionPhase::Listening {
            self.metered.store(0, Ordering::Relaxed);
        }
        if matches!(state.phase, SessionPhase::Idle | SessionPhase::Starting) {
            self.desk.unsaved.lock().take();
        }
        let moved = SessionState { live: state.live.clone(), ..before.clone() } != *state;
        self.desk.world.show(state, moved);
    }

    fn perform(&mut self, at: i64, effect: Effect) {
        match effect {
            Effect::Open { take, mode, note_id } => self.open(at, take, mode, note_id),
            Effect::Reveal { take } => self.reveal(take),
            Effect::Pause { take, paused } => {
                if let Some(mic) = self.takes.get(&take).and_then(|r| r.mic.as_ref()) {
                    mic.set_paused(paused);
                }
            }
            Effect::Finish { take } => self.stop(take),
            Effect::Hold { take } => {
                if let Some(running) = self.takes.get(&take) {
                    self.desk.hold(&running.take, true);
                }
                self.stop(take);
            }
            Effect::Resume { take } => {
                if let Some(running) = self.takes.get(&take) {
                    self.desk.hold(&running.take, false);
                }
            }
            Effect::Forget { take } => {
                if let Some(running) = self.takes.get(&take) {
                    running.take.set_gate(Gate::Dropped);
                }
                self.stop(take);
                self.takes.remove(&take);
            }
            Effect::PasteLast => {
                let desk = self.desk.clone();
                self.queue.push(async move {
                    let last = desk.store.last_dictation().ok().flatten();
                    desk.paste(last.map(|d| d.text)).await;
                });
            }
            Effect::Play(sound) => self.play(sound),
        }
    }

    fn play(&mut self, sound: Sound) {
        let capture = &self.desk.world.settings().capture;
        if capture.sounds {
            self.desk.world.play(sound, capture.sound_volume);
        }
        // The microphone is live from here on. The silencer waits for the sound to end.
        if sound == Sound::Start && capture.mute_others {
            self.muted = true;
            let _ = self.others.send(true);
        }
    }

    fn open(&mut self, at: i64, id: TakeId, mode: SessionMode, note_id: Option<String>) {
        let desk = &self.desk;
        let world = &desk.world;
        let settings = world.settings();
        let refuse = |problem| (desk.tell)(Event::Refused { take: id, problem });
        if mode == SessionMode::Edit && settings.writing.provider.is_none() {
            return refuse(no_writing_model());
        }

        let app = if mode == SessionMode::Practice { None } else { world.frontmost_app() };
        let mut style = desk.style_for(app.as_ref());
        if mode == SessionMode::Edit {
            style.id = EDIT_STYLE.into();
        }
        let target = match mode {
            SessionMode::Note => Target::Note,
            SessionMode::Practice => Target::Nowhere,
            _ => Target::App,
        };
        let keep = mode != SessionMode::Practice && !is_private(&settings.privacy, app.as_ref());
        let row = desk.new_row(at, app, &style, &settings, note_id);
        let path = keep.then(|| desk.audio_path(&row.dictation.id));
        let take = Arc::new(Take::new(id, mode, target, settings.clone(), style, keep, false, row));

        world.warm(&settings.speech);
        let piece_after =
            (mode == SessionMode::KeepListening).then_some(settings.capture.pause_writes_after_ms);
        let ear = world.listen(desk.request(&settings, piece_after), self.on_heard(&take));
        let ear: SharedEar = Arc::new(Mutex::new(Some(ear)));
        match world.record(&settings.capture, path.as_deref(), self.on_captured(id, ear.clone())) {
            Ok(mic) => {
                self.takes.insert(id, Running { take, mic: Some(mic), ear });
            }
            Err(problem) => {
                if let Some(ear) = ear.lock().take() {
                    ear.cancel();
                }
                refuse(problem);
            }
        }
    }

    fn on_captured(&self, id: TakeId, ear: SharedEar) -> Box<dyn Fn(Captured) + Send + Sync> {
        let (desk, metered) = (self.desk.clone(), self.metered.clone());
        Box::new(move |captured| match captured {
            Captured::Samples(samples) => {
                if let Some(ear) = &*ear.lock() {
                    ear.push(samples);
                }
            }
            Captured::Level(level) => {
                if metered.load(Ordering::Relaxed) == id {
                    desk.world.level(level);
                }
            }
            Captured::Started { .. } => {
                metered.store(id, Ordering::Relaxed);
                (desk.tell)(Event::Live { take: id });
            }
            Captured::Silent { microphone } => {
                let message = format!(
                    "No sound is coming from {microphone}. Check that it is not muted, or choose another microphone."
                );
                (desk.tell)(Event::Trouble {
                    take: id,
                    problem: problem(ProblemKind::MicrophoneSilent, message),
                });
            }
            Captured::NotSaved(problem) => (desk.tell)(Event::Trouble { take: id, problem }),
            Captured::Lost(problem) => (desk.tell)(Event::Lost { take: id, problem }),
        })
    }

    fn on_heard(&self, take: &Arc<Take>) -> Box<dyn Fn(Heard) + Send + Sync> {
        let (desk, queue, take) = (self.desk.clone(), self.queue.clone(), take.clone());
        let limit_ms = take.settings.capture.stop_after_silence_secs * 1000;
        Box::new(move |heard| match heard {
            Heard::Words(words) => {
                if take.settings.speech.live_words {
                    (desk.tell)(Event::Words { take: take.id, words });
                }
            }
            Heard::Piece(words) => {
                take.add_piece(words);
                let (desk, take) = (desk.clone(), take.clone());
                queue.push(async move {
                    // Whatever stops this also stops the end of the recording, which says so.
                    let _ = desk.write_waiting(&take).await;
                });
            }
            Heard::Quiet { ms } => {
                if limit_ms > 0 {
                    (desk.tell)(Event::Quiet { take: take.id, ms, limit_ms });
                }
            }
        })
    }

    /// The recording counts from here on.
    fn reveal(&mut self, id: TakeId) {
        let Some(running) = self.takes.get(&id) else { return };
        let (desk, take) = (self.desk.clone(), running.take.clone());
        if take.target == Target::Note && take.note_id().is_none() {
            match desk.store.create_note("", "", "") {
                Ok(note) => {
                    *take.made_note.lock() = true;
                    take.row.lock().dictation.note_id = Some(note.id.clone());
                    desk.world.changed(Changed::Notes);
                    (desk.tell)(Event::NoteReady { take: id, note_id: note.id });
                }
                Err(e) => {
                    return (desk.tell)(Event::Refused { take: id, problem: super::desk::store_problem(e) })
                }
            }
        }
        if let Some(problem) = desk.save(&take) {
            (desk.tell)(Event::Trouble { take: id, problem });
        }
        if take.mode == SessionMode::Edit {
            self.runtime.spawn_blocking(move || {
                let text = desk.world.selected_text().filter(|t| !t.trim().is_empty());
                let nothing = text.is_none();
                take.set_selection(text);
                if nothing {
                    (desk.tell)(Event::Refused { take: id, problem: nothing_selected() });
                }
            });
        }
    }

    /// Closes the microphone and lines up everything that follows. Only the first call counts.
    fn stop(&mut self, id: TakeId) {
        let Some(running) = self.takes.get_mut(&id) else { return };
        let Some(mic) = running.mic.take() else { return };
        if std::mem::take(&mut self.muted) {
            let _ = self.others.send(false);
        }
        let (desk, take, ear) = (self.desk.clone(), running.take.clone(), running.ear.clone());
        let hearing = self.runtime.spawn({
            let (desk, take) = (desk.clone(), take.clone());
            async move { desk.hear_live(&take, mic, ear).await }
        });
        self.queue.push(async move {
            desk.conclude(take, hearing).await;
        });
    }

    fn again(&mut self, at: i64, id: &str, answer: oneshot::Sender<Result<DictationDetail, Problem>>) {
        let number = self.machine.next_take();
        let (take, samples) = match self.desk.take_again(id, number, true) {
            Ok(found) => found,
            Err(problem) => {
                let _ = answer.send(Err(problem));
                return;
            }
        };
        self.takes.insert(number, Running { take: take.clone(), mic: None, ear: Arc::default() });
        self.step(at, Event::Again { take: number, mode: take.mode, note_id: take.note_id() });
        let desk = self.desk.clone();
        let hearing = self.runtime.spawn({
            let (desk, take) = (desk.clone(), take.clone());
            async move { Some(desk.hear_again(&take, samples).await) }
        });
        self.queue.push(async move {
            let end = desk.clone().conclude(take.clone(), hearing).await;
            let _ = answer.send(desk.result_of(&take, end.as_ref()));
        });
    }
}

pub fn no_writing_model() -> Problem {
    problem(ProblemKind::WritingModelMissing, "This needs a writing model. Set one up in Settings first.")
}

fn is_private(privacy: &PrivacySettings, app: Option<&AppRef>) -> bool {
    let listed = |app: &AppRef| privacy.private_apps.iter().any(|id| id.eq_ignore_ascii_case(&app.id));
    privacy.private_mode || app.is_some_and(listed)
}

/// Silences and restores other apps on a thread of its own, because some systems take their time.
fn silencer(world: Arc<dyn World>) -> Sender<bool> {
    /// Long enough for the start sound.
    const PAUSE: Duration = Duration::from_millis(300);
    let (send, wishes) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(mut mute) = wishes.recv() {
            while mute {
                match wishes.recv_timeout(PAUSE) {
                    Ok(newer) => mute = newer,
                    Err(_) => break,
                }
            }
            world.mute_others(mute);
        }
    });
    send
}
