use super::*;

/// Drives a machine with a clock that only moves when told to.
struct Desk {
    m: Machine,
    now: i64,
}

impl Desk {
    fn new() -> Self {
        Self { m: Machine::default(), now: 1_000_000 }
    }
    fn send(&mut self, event: Event) -> Vec<Effect> {
        self.m.handle(self.now, event)
    }
    fn wait(&mut self, ms: i64) -> Vec<Effect> {
        let end = self.now + ms;
        let mut fx = vec![];
        while let Some(at) = self.m.next_wake().filter(|at| *at <= end) {
            self.now = at.max(self.now);
            fx.extend(self.m.handle(self.now, Event::Tick));
        }
        self.now = end;
        fx
    }
    fn phase(&self) -> SessionPhase {
        self.m.state().phase
    }
    /// Presses a key, lets sound arrive, and returns the take.
    fn talk(&mut self, action: Action) -> TakeId {
        let fx = self.send(Event::Pressed(action));
        let take = opened(&fx).expect("a press starts a recording");
        self.send(Event::Live { take });
        assert_eq!(self.phase(), SessionPhase::Listening);
        take
    }
    fn hold_for(&mut self, action: Action, ms: i64) -> TakeId {
        let take = self.talk(action);
        self.wait(ms);
        assert!(self.send(Event::Released(action)).contains(&Effect::Finish { take }));
        take
    }
}

fn opened(fx: &[Effect]) -> Option<TakeId> {
    fx.iter().find_map(|e| if let Effect::Open { take, .. } = e { Some(*take) } else { None })
}
fn written(id: &str) -> End {
    End { kind: EndKind::Written, dictation_id: Some(id.into()), words: 3, ..End::default() }
}
fn problem(kind: ProblemKind) -> Problem {
    Problem { kind, message: "x".into(), action: None }
}
fn failed(id: &str) -> End {
    End {
        kind: EndKind::Failed,
        dictation_id: Some(id.into()),
        problem: Some(problem(ProblemKind::Offline)),
        ..End::default()
    }
}

#[test]
fn holding_the_key_records_until_it_is_released() {
    let mut d = Desk::new();
    let fx = d.send(Event::Pressed(Action::Dictate));
    let take = opened(&fx).unwrap();
    assert!(fx.contains(&Effect::Reveal { take }));
    assert_eq!(d.phase(), SessionPhase::Starting, "not listening before sound arrives");
    assert_eq!(d.m.state().started_at, None);
    d.wait(120);
    assert_eq!(d.send(Event::Live { take }), [Effect::Play(Sound::Start)]);
    assert_eq!(d.m.state().started_at, Some(d.now));
    d.wait(400);
    assert!(d.send(Event::Pressed(Action::Dictate)).is_empty(), "key repeat changes nothing");
    assert!(d.send(Event::Released(Action::Dictate)).contains(&Effect::Finish { take }));
    assert_eq!(d.phase(), SessionPhase::Hearing);
    d.send(Event::Tidying { take });
    assert_eq!(d.phase(), SessionPhase::Tidying);
    d.send(Event::Done { take, end: written("a") });
    assert_eq!((d.phase(), d.m.state().words), (SessionPhase::Written, Some(3)));
    d.wait(WRITTEN_MS);
    assert_eq!(*d.m.state(), SessionState::default());
    assert_eq!(d.m.next_wake(), None);
}

#[test]
fn a_tap_goes_hands_free_and_the_next_press_stops() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    d.wait(TAP_MS - 1);
    assert!(d.send(Event::Released(Action::Dictate)).is_empty());
    assert_eq!(d.m.state().mode, SessionMode::HandsFree);
    d.wait(10_000);
    assert!(d.send(Event::Pressed(Action::Dictate)).contains(&Effect::Finish { take }));
    assert!(d.send(Event::Released(Action::Dictate)).is_empty(), "letting go again must not start or stop");
    assert_eq!(d.phase(), SessionPhase::Hearing);
}

#[test]
fn a_double_tap_is_one_short_recording() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    d.wait(80);
    d.send(Event::Released(Action::Dictate));
    d.wait(80);
    let fx = d.send(Event::Pressed(Action::Dictate));
    d.wait(80);
    d.send(Event::Released(Action::Dictate));
    assert!(fx.contains(&Effect::Finish { take }) && opened(&fx).is_none());
    d.send(Event::Done { take, end: End::default() });
    assert_eq!(d.phase(), SessionPhase::NothingHeard);
}

#[test]
fn an_armed_key_shows_nothing_until_it_counts() {
    let mut d = Desk::new();
    let take = opened(&d.send(Event::Armed(Action::Dictate))).unwrap();
    d.send(Event::Live { take });
    assert_eq!(d.phase(), SessionPhase::Idle);
    assert_eq!(d.send(Event::Dropped(Action::Dictate)), [Effect::Forget { take }]);

    let take = opened(&d.send(Event::Armed(Action::Dictate))).unwrap();
    d.wait(100);
    let live = d.now;
    d.send(Event::Live { take });
    d.wait(150);
    let fx = d.send(Event::Pressed(Action::Dictate));
    assert!(opened(&fx).is_none(), "the first words were already being captured");
    assert!(fx.contains(&Effect::Reveal { take }));
    assert_eq!((d.phase(), d.m.state().started_at), (SessionPhase::Listening, Some(live)));
    // Down 250 ms after the key: a release soon after is still a tap, measured from the key.
    d.wait(40);
    d.send(Event::Released(Action::Dictate));
    assert_eq!(d.m.state().mode, SessionMode::HandsFree);
}

#[test]
fn a_lost_key_event_cannot_leave_the_microphone_open() {
    let mut d = Desk::new();
    let take = opened(&d.send(Event::Armed(Action::Dictate))).unwrap();
    assert_eq!(d.wait(ARMED_LIMIT_MS), [Effect::Forget { take }]);
}

#[test]
fn a_problem_while_armed_is_told_only_when_the_key_counts() {
    let mut d = Desk::new();
    let take = opened(&d.send(Event::Armed(Action::Dictate))).unwrap();
    d.send(Event::Refused { take, problem: problem(ProblemKind::MicrophoneDenied) });
    assert_eq!(d.phase(), SessionPhase::Idle);
    let fx = d.send(Event::Pressed(Action::Dictate));
    assert!(fx.contains(&Effect::Forget { take }) && !fx.contains(&Effect::Reveal { take }));
    assert_eq!(d.phase(), SessionPhase::Failed);
    d.send(Event::Released(Action::Dictate));
    assert_eq!(d.m.state().problem.as_ref().unwrap().kind, ProblemKind::MicrophoneDenied);
}

#[test]
fn a_cancelled_recording_comes_back_within_eight_seconds() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    d.wait(2_000);
    assert_eq!(d.send(Event::Pressed(Action::Cancel)), [Effect::Hold { take }]);
    assert_eq!((d.phase(), d.m.state().undo_until), (SessionPhase::Cancelled, Some(d.now + UNDO_MS)));
    d.send(Event::Released(Action::Dictate));
    assert_eq!(d.phase(), SessionPhase::Cancelled);
    d.wait(UNDO_MS - 1);
    assert_eq!(d.send(Event::UndoCancel), [Effect::Resume { take }]);
    d.send(Event::Done { take, end: written("a") });
    assert_eq!(d.phase(), SessionPhase::Written);
}

#[test]
fn a_cancelled_recording_is_forgotten_afterwards() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    d.send(Event::Cancel);
    assert_eq!(d.wait(UNDO_MS), [Effect::Forget { take }]);
    assert_eq!(d.phase(), SessionPhase::Idle);
    assert!(d.send(Event::UndoCancel).is_empty());

    // A new recording takes the place of the old one at once.
    let old = d.talk(Action::Dictate);
    d.send(Event::Cancel);
    let fx = d.send(Event::Pressed(Action::Dictate));
    assert!(fx.contains(&Effect::Forget { take: old }) && opened(&fx).is_some());
    assert!(d.send(Event::UndoCancel).is_empty());
}

#[test]
fn cancelling_while_tidying_holds_the_text_back() {
    let mut d = Desk::new();
    let take = d.hold_for(Action::Dictate, 2_000);
    d.send(Event::Tidying { take });
    assert_eq!(d.send(Event::Cancel), [Effect::Hold { take }]);
    // It was already being pasted: the state tells the truth.
    d.send(Event::Done { take, end: written("a") });
    assert_eq!(d.phase(), SessionPhase::Written);
}

#[test]
fn a_lost_microphone_finishes_with_what_was_said() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    d.wait(5_000);
    let fx = d.send(Event::Lost { take, problem: problem(ProblemKind::MicrophoneMissing) });
    assert!(fx.contains(&Effect::Finish { take }));
    d.send(Event::Done { take, end: written("a") });
    assert_eq!(d.phase(), SessionPhase::Written);
    assert_eq!(d.m.state().problem.as_ref().unwrap().kind, ProblemKind::MicrophoneMissing);

    let take = d.talk(Action::Dictate);
    d.send(Event::Lost { take, problem: problem(ProblemKind::MicrophoneMissing) });
    d.send(Event::Done { take, end: End::default() });
    assert_eq!(d.phase(), SessionPhase::Failed, "\"nothing heard\" would blame the speaker");
}

#[test]
fn a_silent_microphone_is_mentioned_until_words_arrive() {
    let mut d = Desk::new();
    let take = opened(&d.send(Event::Toggle(SessionMode::HandsFree))).unwrap();
    d.send(Event::Trouble { take, problem: problem(ProblemKind::MicrophoneSilent) });
    assert_eq!(d.phase(), SessionPhase::Starting);
    assert!(d.m.state().problem.is_some());
    d.send(Event::Live { take });
    assert!(d.m.state().problem.is_none());
}

#[test]
fn nothing_selected_ends_an_edit_before_it_begins() {
    let mut d = Desk::new();
    let take = d.talk(Action::EditSelection);
    let fx = d.send(Event::Refused { take, problem: problem(ProblemKind::NothingSelected) });
    assert!(fx.contains(&Effect::Forget { take }));
    assert_eq!((d.phase(), d.m.state().mode), (SessionPhase::Failed, SessionMode::Edit));
    assert!(d.send(Event::Released(Action::EditSelection)).is_empty());
}

#[test]
fn a_second_dictation_does_not_wait_for_the_first() {
    let mut d = Desk::new();
    let first = d.hold_for(Action::Dictate, 1_000);
    d.wait(100);
    let second = d.talk(Action::Dictate);
    assert_ne!(first, second);
    d.send(Event::Tidying { take: first });
    d.send(Event::Done { take: first, end: written("a") });
    assert_eq!(d.phase(), SessionPhase::Listening, "the older result must not cover the recording");
    d.wait(1_000);
    d.send(Event::Released(Action::Dictate));
    d.send(Event::Done { take: second, end: written("b") });
    assert_eq!(d.m.state().dictation_id.as_deref(), Some("b"));
    d.wait(WRITTEN_MS);
    assert_eq!(d.phase(), SessionPhase::Idle);
}

#[test]
fn an_older_failure_is_told_once_the_newer_dictation_is_done() {
    let mut d = Desk::new();
    let first = d.hold_for(Action::Dictate, 1_000);
    let second = d.talk(Action::Dictate);
    d.send(Event::Done { take: first, end: failed("a") });
    assert_eq!(d.phase(), SessionPhase::Listening);
    d.wait(1_000);
    d.send(Event::Released(Action::Dictate));
    d.send(Event::Done { take: second, end: written("b") });
    d.wait(WRITTEN_MS);
    assert_eq!((d.phase(), d.m.state().dictation_id.as_deref()), (SessionPhase::Failed, Some("a")));
    d.send(Event::Dismiss);
    assert_eq!(d.phase(), SessionPhase::Idle);
}

#[test]
fn keep_listening_reports_pieces_and_stops_when_asked() {
    let mut d = Desk::new();
    let take = opened(&d.send(Event::Toggle(SessionMode::KeepListening))).unwrap();
    d.send(Event::Live { take });
    d.send(Event::Words { take, words: LiveWords { settled: "hello".into(), moving: String::new() } });
    d.send(Event::Piece { take, words: 4, app_name: None, problem: None });
    assert_eq!((d.phase(), d.m.state().words), (SessionPhase::Listening, Some(4)));
    assert_eq!(d.m.state().live, None);
    assert!(d.send(Event::Quiet { take, ms: 60_000, limit_ms: 2_000 }).is_empty(), "silence is part of it");
    assert!(d.send(Event::StopAsked { take }).contains(&Effect::Finish { take }));
    d.send(Event::Done { take, end: written("a") });
    assert_eq!(d.phase(), SessionPhase::Written);
}

#[test]
fn silence_stops_only_hands_free() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    assert!(d.send(Event::Quiet { take, ms: 9_000, limit_ms: 5_000 }).is_empty(), "the key is still down");
    d.send(Event::Released(Action::Dictate));
    assert!(d.send(Event::Quiet { take, ms: 9_000, limit_ms: 0 }).is_empty(), "switched off");
    assert!(d.send(Event::Quiet { take, ms: 5_000, limit_ms: 5_000 }).contains(&Effect::Finish { take }));
}

#[test]
fn only_notes_pause_and_they_remember_their_note() {
    let mut d = Desk::new();
    d.talk(Action::Dictate);
    assert!(d.send(Event::Pause(true)).is_empty());
    d.send(Event::Cancel);

    let take = d.talk(Action::QuickNote);
    d.wait(900);
    assert!(d.send(Event::Released(Action::QuickNote)).is_empty(), "a slow press must not end the note");
    d.send(Event::NoteReady { take, note_id: "n".into() });
    assert_eq!(d.send(Event::Pause(true)), [Effect::Pause { take, paused: true }]);
    assert_eq!(d.phase(), SessionPhase::Paused);
    assert_eq!(d.send(Event::Pause(false)), [Effect::Pause { take, paused: false }]);
    d.send(Event::Pressed(Action::QuickNote));
    assert_eq!((d.phase(), d.m.state().note_id.as_deref()), (SessionPhase::Hearing, Some("n")));
}

#[test]
fn an_hour_is_mentioned_and_nothing_is_dropped() {
    let mut d = Desk::new();
    let take = d.talk(Action::Dictate);
    d.wait(100);
    d.send(Event::Released(Action::Dictate));
    assert_eq!(d.wait(2 * LONG_RECORDING_MS), [Effect::Play(Sound::Problem)]);
    assert_eq!(d.phase(), SessionPhase::Listening);
    assert!(d.m.state().problem.is_some());
    assert!(d.send(Event::Stop).contains(&Effect::Finish { take }));
}

#[test]
fn practice_shows_the_text_and_cannot_be_undone() {
    let mut d = Desk::new();
    let fx = d.send(Event::Start { mode: SessionMode::Practice, note_id: None });
    let take = opened(&fx).unwrap();
    d.send(Event::Stop);
    d.send(Event::Done { take, end: End { text: Some("Hello.".into()), ..written("") } });
    assert_eq!(d.m.state().live.as_ref().unwrap().settled, "Hello.");
    d.wait(WRITTEN_MS);
    let take = opened(&d.send(Event::Start { mode: SessionMode::Practice, note_id: None })).unwrap();
    assert_eq!(d.send(Event::Cancel), [Effect::Forget { take }]);
    assert_eq!(d.phase(), SessionPhase::Idle);
}

#[test]
fn events_from_an_old_take_change_nothing() {
    let mut d = Desk::new();
    let old = d.talk(Action::Dictate);
    d.send(Event::Cancel);
    let new = d.talk(Action::Dictate);
    let before = d.m.state().clone();
    for event in [
        Event::Lost { take: old, problem: problem(ProblemKind::Unknown) },
        Event::Refused { take: old, problem: problem(ProblemKind::Unknown) },
        Event::Words { take: old, words: LiveWords { settled: "x".into(), moving: String::new() } },
        Event::StopAsked { take: old },
        Event::Done { take: old, end: written("a") },
    ] {
        assert!(d.send(event).is_empty());
    }
    assert_eq!(*d.m.state(), before);
    assert!(d.send(Event::Cancel).contains(&Effect::Hold { take: new }));
}
