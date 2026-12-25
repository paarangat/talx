//! SQLite storage. One file, `talx.db`, in the app's data folder. Cloning is cheap.

use crate::*;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// API keys found in plain text by a version before 1.0. The caller moves them to the keychain
/// and then calls [`Store::forget_old_keys`].
#[derive(Clone, Debug)]
pub struct OldKey {
    pub provider: ProviderId,
    pub key: String,
}

#[derive(Clone)]
pub struct Store {
    // Owner: core. Replace with Arc<Mutex<Connection>>.
    _p: std::sync::Arc<()>,
}

impl Store {
    /// Opens or creates `dir/talx.db`, brings an older database up to date without losing
    /// anything, and creates the built-in styles.
    pub fn open(_dir: &Path) -> Result<Self> { todo!() }
    pub fn open_in_memory() -> Result<Self> { todo!() }

    pub fn old_keys(&self) -> Result<Vec<OldKey>> { todo!() }
    pub fn forget_old_keys(&self) -> Result<()> { todo!() }

    // Settings. Unknown or broken fields fall back to their default one by one.
    pub fn settings(&self) -> Settings { todo!() }
    pub fn save_settings(&self, _s: &Settings) -> Result<()> { todo!() }
    /// Small values that are not settings: window position, "last version seen".
    pub fn meta(&self, _key: &str) -> Option<String> { todo!() }
    pub fn set_meta(&self, _key: &str, _value: &str) -> Result<()> { todo!() }

    // Dictations. The detail carries marks and changes; the list does not need them.
    /// Inserts or replaces.
    pub fn put_dictation(&self, _d: &DictationDetail) -> Result<()> { todo!() }
    pub fn dictation(&self, _id: &str) -> Result<DictationDetail> { todo!() }
    pub fn dictations(&self, _q: &DictationQuery) -> Result<Vec<Dictation>> { todo!() }
    pub fn last_dictation(&self) -> Result<Option<Dictation>> { todo!() }
    /// Rows left `Pending` by a crash.
    pub fn pending_dictations(&self) -> Result<Vec<Dictation>> { todo!() }
    pub fn put_back(&self, _id: &str, _change_id: u32) -> Result<DictationDetail> { todo!() }
    /// A hand edit. Marks are worked out again; a one-word swap is reported by
    /// [`Store::suggest_word`].
    pub fn set_dictation_text(&self, _id: &str, _text: &str) -> Result<DictationDetail> { todo!() }
    /// Hidden at once, erased with their audio by the next [`Store::sweep`] after ten minutes.
    pub fn delete_dictations(&self, _ids: &[String]) -> Result<()> { todo!() }
    pub fn restore_dictations(&self, _ids: &[String]) -> Result<()> { todo!() }
    pub fn clear_history(&self) -> Result<()> { todo!() }
    pub fn set_has_audio(&self, _id: &str, _has: bool) -> Result<()> { todo!() }
    /// Applies retention. Returns ids whose audio file the caller must delete. Daily totals
    /// survive, so the year view and streak do not shrink.
    pub fn sweep(&self, _privacy: &PrivacySettings, _now_ms: i64) -> Result<Vec<String>> { todo!() }
    pub fn stats(&self, _typing_wpm: u32) -> Result<Stats> { todo!() }
    /// Local dates, inclusive, oldest first, only days with words.
    pub fn days(&self, _from: &str, _to: &str) -> Result<Vec<DayTotal>> { todo!() }

    // Notes.
    pub fn notes(&self, _text: &str) -> Result<Vec<NoteSummary>> { todo!() }
    pub fn note(&self, _id: &str) -> Result<Note> { todo!() }
    pub fn create_note(&self, _title: &str, _doc: &str, _markdown: &str) -> Result<Note> { todo!() }
    pub fn save_note(&self, _n: &NoteSave) -> Result<Note> { todo!() }
    pub fn pin_note(&self, _id: &str, _pinned: bool) -> Result<()> { todo!() }
    pub fn delete_note(&self, _id: &str) -> Result<()> { todo!() }
    pub fn restore_note(&self, _id: &str) -> Result<()> { todo!() }
    pub fn add_note_recording(&self, _note_id: &str, _r: &NoteRecording) -> Result<()> { todo!() }

    // Dictionary.
    pub fn words(&self) -> Result<Vec<Word>> { todo!() }
    /// Empty id creates. The same word twice is merged, not duplicated.
    pub fn save_word(&self, _w: &Word) -> Result<Word> { todo!() }
    pub fn delete_word(&self, _id: &str) -> Result<()> { todo!() }
    pub fn teach_word(&self, _heard: &str, _word: &str) -> Result<Word> { todo!() }
    pub fn count_word_uses(&self, _ids: &[String]) -> Result<()> { todo!() }
    /// CSV: `word,heard,heard,…`. Accepts Wispr Flow and plain one-word-per-line files.
    pub fn import_words(&self, _csv: &str) -> Result<ImportReport> { todo!() }
    pub fn export_words(&self) -> Result<String> { todo!() }

    // Snippets.
    pub fn snippets(&self) -> Result<Vec<Snippet>> { todo!() }
    pub fn save_snippet(&self, _s: &Snippet) -> Result<Snippet> { todo!() }
    pub fn delete_snippet(&self, _id: &str) -> Result<()> { todo!() }
    pub fn count_snippet_uses(&self, _ids: &[String]) -> Result<()> { todo!() }

    // Styles.
    pub fn styles(&self) -> Result<Vec<Style>> { todo!() }
    pub fn save_style(&self, _s: &Style) -> Result<Style> { todo!() }
    pub fn delete_style(&self, _id: &str) -> Result<()> { todo!() }
    /// The style for an app: an exact app match, then the built-in guess (mail, chat, code), then
    /// "Everything else".
    pub fn style_for(&self, _app: Option<&AppRef>) -> Result<Style> { todo!() }

    // Everything at once.
    /// One readable JSON file. Never contains API keys.
    pub fn export_all(&self) -> Result<String> { todo!() }
    /// Merges; existing entries win.
    pub fn import_all(&self, _json: &str) -> Result<ImportReport> { todo!() }
    pub fn erase_everything(&self) -> Result<()> { todo!() }
}
