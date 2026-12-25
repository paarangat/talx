use super::{aside, write_file, wrong, Answer, App};
use crate::app::Talx;
use crate::notes;
use crate::session::{ask, no_writing_model, store_problem, tidy, Job};
use std::path::Path;
use std::sync::Arc;
use talx_core::*;
use talx_engine::audio::{levels_of, read_file, write_wav};
use talx_engine::{Request, RATE};
use tauri::{command, AppHandle, Emitter};

#[command(async)]
pub fn list_notes(talx: App<'_>, text: String) -> Answer<Vec<NoteSummary>> {
    talx.store.notes(&text).map_err(store_problem)
}

#[command(async)]
pub fn get_note(talx: App<'_>, id: String) -> Answer<Note> {
    talx.store.note(&id).map_err(store_problem)
}

/// No file yet: a note that is opened and left again should not leave an empty one behind.
#[command(async)]
pub fn create_note(talx: App<'_>) -> Answer<Note> {
    let note = talx.store.create_note("", "", "").map_err(store_problem)?;
    talx.changed(Changed::Notes);
    Ok(note)
}

#[command(async)]
pub fn save_note(talx: App<'_>, note: NoteSave) -> Answer<Note> {
    let note = talx.store.save_note(&note).map_err(store_problem)?;
    notes::keep_file(&talx.settings(), &note);
    talx.changed(Changed::Notes);
    Ok(note)
}

#[command(async)]
pub fn pin_note(talx: App<'_>, id: String, pinned: bool) -> Answer<()> {
    talx.store.pin_note(&id, pinned).map_err(store_problem)?;
    talx.changed(Changed::Notes);
    Ok(())
}

#[command(async)]
pub fn delete_note(talx: App<'_>, id: String) -> Answer<()> {
    talx.store.delete_note(&id).map_err(store_problem)?;
    if let Some(folder) = &talx.settings().notes.markdown_folder {
        if let Err(e) = notes::unmirror(Path::new(folder), &id) {
            log::warn!("the file of a deleted note is still there: {}", e.kind());
        }
    }
    talx.changed(Changed::Notes);
    Ok(())
}

#[command(async)]
pub fn restore_note(talx: App<'_>, id: String) -> Answer<()> {
    talx.store.restore_note(&id).map_err(store_problem)?;
    let note = talx.store.note(&id).map_err(store_problem)?;
    notes::keep_file(&talx.settings(), &note);
    talx.changed(Changed::Notes);
    Ok(())
}

#[command]
pub async fn act_on_note(talx: App<'_>, id: String, action: NoteAction) -> Answer<String> {
    let settings = talx.settings();
    if settings.writing.provider.is_none() {
        return Err(no_writing_model());
    }
    let note = talx.store.note(&id).map_err(store_problem)?;
    if note.markdown.trim().is_empty() {
        return Err(wrong("This note is still empty. Write or say something first."));
    }
    let answer =
        ask(&*talx.world, &settings.writing, &prompt::note(action, &note.title, &note.markdown)).await?;
    // The page says it in its own words when there is nothing to show.
    Ok(if answer.trim_end_matches('.') == prompt::NOTHING { String::new() } else { answer })
}

#[command]
pub async fn transcribe_file(app: AppHandle, talx: App<'_>, path: String) -> Answer<Note> {
    let talx = talx.inner().clone();
    let settings = talx.settings();
    let title = Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let samples = Arc::new(aside(move || read_file(Path::new(&path))).await??);

    let vocabulary = talx.store.words().map_err(store_problem)?.into_iter().map(|w| w.word).collect();
    let request = Request { speech: settings.speech.clone(), vocabulary, piece_after_ms: None };
    let progress = move |part: f32| drop(app.emit("file-progress", part));
    let heard = talx.engine.transcribe(samples.clone(), &request, progress).await?;
    if heard.text.trim().is_empty() {
        return Err(wrong("Talx heard no words in this file."));
    }
    let style = talx.store.style_for(None).map_err(store_problem)?;
    let job = Job {
        heard: &heard.text,
        language: heard.language.as_deref(),
        style: &style,
        strength: style.strength,
        settings: &settings,
    };
    let text = tidy(&*talx.world, &talx.store, job, || {}).await.cleaned.text;
    aside(move || keep(&talx, &title, &text, heard.text, &samples)).await?
}

/// Makes the note, with the recording at its top when recordings are kept.
fn keep(talx: &Arc<Talx>, title: &str, text: &str, transcript: String, samples: &[f32]) -> Answer<Note> {
    let settings = talx.settings();
    let id = talx.store.create_note(title, "", "").map_err(store_problem)?.id;
    if let Err(e) = notes::append(&talx.store, &id, text) {
        let _ = talx.store.delete_note(&id);
        return Err(store_problem(e));
    }

    let mut recording = NoteRecording {
        id: new_id(),
        created_at: now_ms(),
        duration_ms: (samples.len() as u64 * 1000 / u64::from(RATE)) as u32,
        levels: levels_of(samples),
        has_audio: false,
        transcript,
    };
    if settings.privacy.audio != AudioRetention::UntilWritten && !settings.privacy.private_mode {
        if let Some(path) = talx.audio_path(&recording.id) {
            // The words are safe. Without room for the sound, the note still is what was asked for.
            match write_wav(&path, samples) {
                Ok(()) => recording.has_audio = true,
                Err(e) => log::warn!("the sound of a note was not kept: {}", e.kind()),
            }
        }
    }
    talx.store.add_note_recording(&id, &recording).map_err(store_problem)?;
    let note = talx.store.note(&id).map_err(store_problem)?;
    notes::keep_file(&settings, &note);
    talx.changed(Changed::Notes);
    Ok(note)
}

#[command]
pub async fn export_note(talx: App<'_>, id: String, path: String) -> Answer<()> {
    let note = talx.store.note(&id).map_err(store_problem)?;
    aside(move || {
        let title = note.title.trim();
        let heading = if title.is_empty() { String::new() } else { format!("# {title}\n\n") };
        write_file(&path, &format!("{heading}{}\n", note.markdown.trim_end()))
    })
    .await?
}
