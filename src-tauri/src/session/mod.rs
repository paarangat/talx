//! Talking and everything that follows from it.
//!
//! [`machine`] decides, [`runner`] carries out, [`desk`] turns recordings into saved and written
//! text, and [`world`] is all of the outside they are allowed to touch.

mod desk;
mod live;
mod machine;
mod queue;
mod runner;
mod take;
mod text;
mod world;

pub use desk::store_problem;
pub use live::LiveWorld;
pub use machine::Action;
pub use runner::no_writing_model;
pub use take::EDIT_STYLE;
pub use text::{ask, fill, tidy, Job, Piece};
pub use world::World;

use desk::{broken, Desk};
use machine::{End, EndKind, Event};
use parking_lot::Mutex;
use queue::Queue;
use runner::{Msg, Runner};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use talx_core::store::Store;
use talx_core::*;
use talx_engine::problem;
use tokio::runtime::Handle;

/// The one session of this app. All calls return at once.
#[derive(Clone)]
pub struct Session {
    send: Sender<Msg>,
    state: Arc<Mutex<SessionState>>,
    desk: Arc<Desk>,
    queue: Queue,
    runtime: Handle,
}

impl Session {
    pub fn new(
        world: Arc<dyn World>,
        store: Store,
        audio_dir: PathBuf,
        runtime: Handle,
    ) -> std::io::Result<Self> {
        let (send, inbox) = channel();
        let tell = send.clone();
        let desk = Arc::new(Desk {
            world,
            store,
            audio_dir,
            tell: Box::new(move |event| drop(tell.send(Msg::Event { at: now_ms(), event }))),
            unsaved: Mutex::default(),
        });
        let queue = Queue::new(&runtime);
        let state = Arc::<Mutex<SessionState>>::default();
        let runner = Runner::new(desk.clone(), queue.clone(), runtime.clone(), state.clone());
        std::thread::Builder::new().name("talx-session".into()).spawn(move || runner.run(&inbox))?;
        Ok(Self { send, state, desk, queue, runtime })
    }

    fn tell(&self, event: Event) {
        (self.desk.tell)(event);
    }

    /// A key that may still turn out to be typing: record, but show nothing.
    pub fn armed(&self, action: Action) {
        self.tell(Event::Armed(action));
    }

    pub fn dropped(&self, action: Action) {
        self.tell(Event::Dropped(action));
    }

    pub fn pressed(&self, action: Action) {
        self.tell(Event::Pressed(action));
    }

    pub fn released(&self, action: Action) {
        self.tell(Event::Released(action));
    }

    /// Whatever goes wrong after this becomes part of the state.
    pub fn start(&self, mode: SessionMode, note_id: Option<String>) -> Result<(), Problem> {
        if crate::records(self.state().phase) {
            return Err(problem(
                ProblemKind::Unknown,
                "Talx is already recording. Stop that recording first.",
            ));
        }
        self.tell(Event::Start { mode, note_id });
        Ok(())
    }

    pub fn stop(&self) {
        self.tell(Event::Stop);
    }

    pub fn cancel(&self) {
        self.tell(Event::Cancel);
    }

    pub fn undo_cancel(&self) -> Result<(), Problem> {
        if self.state().phase != SessionPhase::Cancelled {
            return Err(problem(ProblemKind::Unknown, "It is too late to bring this recording back."));
        }
        self.tell(Event::UndoCancel);
        Ok(())
    }

    pub fn toggle(&self, mode: SessionMode) {
        self.tell(Event::Toggle(mode));
    }

    pub fn pause(&self, paused: bool) {
        self.tell(Event::Pause(paused));
    }

    pub fn dismiss(&self) {
        self.tell(Event::Dismiss);
    }

    pub fn paste_last(&self) {
        self.tell(Event::Pressed(Action::PasteLast));
    }

    pub fn state(&self) -> SessionState {
        self.state.lock().clone()
    }

    /// Shows a problem in the pill, unless a recording has the floor.
    pub fn say(&self, problem: Problem) {
        self.tell(Event::Say {
            end: End { kind: EndKind::Failed, problem: Some(problem), ..End::default() },
        });
    }

    /// Writes text into the app in front, after everything that is already on its way.
    pub fn paste(&self, text: String) {
        let desk = self.desk.clone();
        self.queue.push(async move { desk.paste(Some(text)).await });
    }

    /// Hears a saved recording again. From the pill the text goes where it was meant to go;
    /// from the history it only goes into the history.
    pub async fn retry(&self, id: String) -> Result<DictationDetail, Problem> {
        let state = self.state();
        let shown = state.phase == SessionPhase::Failed && state.dictation_id.as_deref() == Some(id.as_str());
        let world = self.desk.world.clone();
        let from_pill =
            shown && !tokio::task::spawn_blocking(move || world.talx_in_front()).await.unwrap_or(true);
        if !from_pill {
            let result = self.desk.retry_quietly(&id).await;
            if shown && result.is_ok() {
                self.dismiss();
            }
            return result;
        }
        let (answer, result) = tokio::sync::oneshot::channel();
        let _ = self.send.send(Msg::Again { at: now_ms(), id, answer });
        result.await.unwrap_or_else(|_| Err(broken()))
    }

    /// Hears recordings again that a crash left without words.
    pub fn recover(&self, pending: Vec<Dictation>) {
        let desk = self.desk.clone();
        self.runtime.spawn(async move { desk.recover(pending).await });
    }
}
