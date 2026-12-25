use super::{aside, read_text, write_file, wrong, Answer, App};
use crate::session::{store_problem, tidy, Job};
use talx_core::*;
use tauri::command;

#[command(async)]
pub fn list_words(talx: App<'_>) -> Answer<Vec<Word>> {
    talx.store.words().map_err(store_problem)
}

#[command(async)]
pub fn save_word(talx: App<'_>, word: Word) -> Answer<Word> {
    if word.word.trim().is_empty() {
        return Err(wrong("Type the word first."));
    }
    let word = talx.store.save_word(&word).map_err(store_problem)?;
    talx.changed(Changed::Dictionary);
    Ok(word)
}

#[command(async)]
pub fn delete_word(talx: App<'_>, id: String) -> Answer<()> {
    talx.store.delete_word(&id).map_err(store_problem)?;
    talx.changed(Changed::Dictionary);
    Ok(())
}

#[command(async)]
pub fn teach_word(talx: App<'_>, heard: String, word: String) -> Answer<Word> {
    if heard.trim().is_empty() || word.trim().is_empty() {
        return Err(wrong("Talx needs the word it heard and the word you meant."));
    }
    let word = talx.store.teach_word(&heard, &word).map_err(store_problem)?;
    talx.changed(Changed::Dictionary);
    Ok(word)
}

#[command]
pub async fn import_words(talx: App<'_>, path: String) -> Answer<ImportReport> {
    let talx = talx.inner().clone();
    aside(move || {
        let report = talx.store.import_words(&read_text(&path)?).map_err(store_problem)?;
        talx.changed(Changed::Dictionary);
        Ok(report)
    })
    .await?
}

#[command]
pub async fn export_words(talx: App<'_>, path: String) -> Answer<()> {
    let words = talx.store.export_words().map_err(store_problem)?;
    aside(move || write_file(&path, &words)).await?
}

#[command(async)]
pub fn list_snippets(talx: App<'_>) -> Answer<Vec<Snippet>> {
    talx.store.snippets().map_err(store_problem)
}

#[command(async)]
pub fn save_snippet(talx: App<'_>, snippet: Snippet) -> Answer<Snippet> {
    if snippet.say.trim().is_empty() {
        return Err(wrong("Type what you want to say first."));
    }
    if snippet.write.trim().is_empty() {
        return Err(wrong("Type what Talx should write."));
    }
    let snippet = talx.store.save_snippet(&snippet).map_err(store_problem)?;
    talx.changed(Changed::Snippets);
    Ok(snippet)
}

#[command(async)]
pub fn delete_snippet(talx: App<'_>, id: String) -> Answer<()> {
    talx.store.delete_snippet(&id).map_err(store_problem)?;
    talx.changed(Changed::Snippets);
    Ok(())
}

#[command(async)]
pub fn list_styles(talx: App<'_>) -> Answer<Vec<Style>> {
    talx.store.styles().map_err(store_problem)
}

#[command(async)]
pub fn save_style(talx: App<'_>, style: Style) -> Answer<Style> {
    if style.name.trim().is_empty() {
        return Err(wrong("Give the style a name first."));
    }
    let style = talx.store.save_style(&style).map_err(store_problem)?;
    talx.changed(Changed::Styles);
    Ok(style)
}

#[command(async)]
pub fn delete_style(talx: App<'_>, id: String) -> Answer<()> {
    talx.store.delete_style(&id).map_err(store_problem)?;
    talx.changed(Changed::Styles);
    Ok(())
}

#[command]
pub async fn preview_style(talx: App<'_>, style: Style, sample: String) -> Answer<StylePreview> {
    let settings = talx.settings();
    let job =
        Job { heard: &sample, language: None, style: &style, strength: style.strength, settings: &settings };
    let cleaned = tidy(&*talx.world, &talx.store, job, || {}).await.cleaned;
    Ok(StylePreview { marks: cleaned.marks, text: cleaned.text })
}
