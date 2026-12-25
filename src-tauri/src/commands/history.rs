use super::{aside, wrong, Answer, App};
use crate::session::{fill, no_writing_model, store_problem, tidy, Job, Piece, EDIT_STYLE};
use crate::windows;
use std::time::Duration;
use talx_core::*;
use talx_engine::Transcript;
use tauri::{command, AppHandle};

#[command(async)]
pub fn list_dictations(talx: App<'_>, query: DictationQuery) -> Answer<Vec<Dictation>> {
    let query = DictationQuery { limit: query.limit.clamp(1, 500), ..query };
    talx.store.dictations(&query).map_err(store_problem)
}

#[command(async)]
pub fn get_dictation(talx: App<'_>, id: String) -> Answer<DictationDetail> {
    talx.store.dictation(&id).map_err(store_problem)
}

#[command(async)]
pub fn set_dictation_text(talx: App<'_>, id: String, text: String) -> Answer<DictationDetail> {
    let row = talx.store.set_dictation_text(&id, &text).map_err(store_problem)?;
    talx.changed(Changed::History);
    Ok(row)
}

#[command(async)]
pub fn put_back(talx: App<'_>, id: String, change_id: u32) -> Answer<DictationDetail> {
    let row = talx.store.put_back(&id, change_id).map_err(store_problem)?;
    talx.changed(Changed::History);
    Ok(row)
}

#[command]
pub async fn retry_dictation(talx: App<'_>, id: String) -> Answer<DictationDetail> {
    talx.session.retry(id).await
}

#[command]
pub async fn restyle_dictation(talx: App<'_>, id: String, strength: Strength) -> Answer<DictationDetail> {
    let mut row = talx.store.dictation(&id).map_err(store_problem)?;
    if row.dictation.style_id.as_deref() == Some(EDIT_STYLE) {
        return Err(wrong("This was an edit of selected text, so there are no spoken words to tidy."));
    }
    if row.dictation.raw.trim().is_empty() {
        return Err(wrong("There are no words here yet. Try hearing the recording again."));
    }
    let settings = talx.settings();
    if matches!(strength, Strength::Medium | Strength::Strong) && settings.writing.provider.is_none() {
        return Err(no_writing_model());
    }

    let styles = talx.store.styles().map_err(store_problem)?;
    let chosen = styles.into_iter().find(|s| Some(&s.id) == row.dictation.style_id.as_ref());
    let style = match chosen {
        Some(style) => style,
        None => talx.store.style_for(row.dictation.app.as_ref()).map_err(store_problem)?,
    };
    let heard = row.dictation.raw.clone();
    let language = row.dictation.language.clone();
    let job =
        Job { heard: &heard, language: language.as_deref(), style: &style, strength, settings: &settings };
    let tidied = tidy(&*talx.world, &talx.store, job, || {}).await;

    let place = row.dictation.engine_place;
    fill(
        &mut row,
        Piece { heard: heard.clone(), cleaned: tidied.cleaned },
        &Transcript::default(),
        place,
        tidied.guard,
    );
    row.dictation.strength = strength;
    talx.store.put_dictation(&row).map_err(store_problem)?;
    talx.changed(Changed::History);
    Ok(row)
}

#[command]
pub async fn copy_text(text: String) -> Answer<()> {
    if aside(move || talx_platform::copy(&text)).await? {
        Ok(())
    } else {
        Err(wrong("Talx could not reach the clipboard. Try again."))
    }
}

#[command]
pub async fn paste_dictation(app: AppHandle, talx: App<'_>, id: String) -> Answer<()> {
    let text = talx.store.dictation(&id).map_err(store_problem)?.dictation.text;
    windows::hide_main(&app);
    // The app behind needs a moment to come to the front. Where the system does not say which app
    // that is, the moment has to do.
    aside(|| {
        for _ in 0..10 {
            std::thread::sleep(Duration::from_millis(60));
            if talx_platform::frontmost_app().is_some() {
                break;
            }
        }
    })
    .await?;
    talx.session.paste(text);
    Ok(())
}

#[command(async)]
pub fn delete_dictations(talx: App<'_>, ids: Vec<String>) -> Answer<()> {
    talx.store.delete_dictations(&ids).map_err(store_problem)?;
    talx.changed(Changed::History);
    Ok(())
}

#[command(async)]
pub fn restore_dictations(talx: App<'_>, ids: Vec<String>) -> Answer<()> {
    talx.store.restore_dictations(&ids).map_err(store_problem)?;
    talx.changed(Changed::History);
    Ok(())
}

#[command]
pub async fn clear_history(talx: App<'_>) -> Answer<()> {
    let talx = talx.inner().clone();
    aside(move || {
        talx.store.clear_history().map_err(store_problem)?;
        talx.sweep();
        Ok(())
    })
    .await?
}

#[command(async)]
pub fn recording_path(talx: App<'_>, id: String) -> Option<String> {
    let path = talx.audio_path(&id).filter(|p| p.is_file())?;
    Some(path.to_string_lossy().into_owned())
}

#[command(async)]
pub fn get_stats(talx: App<'_>) -> Answer<Stats> {
    talx.store.stats(talx.settings().general.typing_wpm).map_err(store_problem)
}

#[command(async)]
pub fn list_days(talx: App<'_>, from: String, to: String) -> Answer<Vec<DayTotal>> {
    talx.store.days(&from, &to).map_err(store_problem)
}
