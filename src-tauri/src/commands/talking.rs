use super::{Answer, App};
use crate::session::store_problem;
use talx_core::{SessionMode, SessionState};
use tauri::command;

#[command]
pub fn session_state(talx: App<'_>) -> SessionState {
    talx.session.state()
}

#[command(async)]
pub fn start_dictation(talx: App<'_>, mode: SessionMode, note_id: Option<String>) -> Answer<()> {
    let note_id = note_id.filter(|_| mode == SessionMode::Note);
    if let Some(id) = &note_id {
        // Better to hear it now than after talking for ten minutes.
        talx.store.note(id).map_err(store_problem)?;
    }
    talx.session.start(mode, note_id)
}

#[command]
pub fn stop_dictation(talx: App<'_>) {
    talx.session.stop();
}

#[command]
pub fn cancel_dictation(talx: App<'_>) {
    talx.session.cancel();
}

#[command]
pub fn undo_cancel(talx: App<'_>) -> Answer<()> {
    talx.session.undo_cancel()
}

#[command]
pub fn pause_dictation(talx: App<'_>, paused: bool) {
    talx.session.pause(paused);
}

#[command]
pub fn dismiss_session(talx: App<'_>) {
    talx.session.dismiss();
}
