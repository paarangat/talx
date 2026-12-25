//! Everything at once: export, import, erase.

use super::totals::Counted;
use super::{dictations, legacy, notes, settings, snippets, styles, words, Result, Store, StoreError};
use crate::*;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

/// Raised when an older Talx could no longer read the file.
const FORMAT: u32 = 1;

fn list<T: Serialize>(
    out: &mut String,
    name: &str,
    entries: impl IntoIterator<Item = Result<T>>,
) -> Result<()> {
    out.push_str(&format!(",\n\"{name}\": ["));
    for (n, entry) in entries.into_iter().enumerate() {
        out.push_str(if n == 0 { "\n" } else { ",\n" });
        out.push_str(&serde_json::to_string(&entry?)?);
    }
    out.push_str("\n]");
    Ok(())
}

fn all_ids(conn: &Connection, table: &str) -> Result<Vec<String>> {
    let sql = format!("SELECT id FROM {table} WHERE deleted_at IS NULL ORDER BY created_at, row");
    let ids = conn.prepare(&sql)?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Entries of one list; those that make no sense are counted, not fatal.
fn entries<T: DeserializeOwned>(file: &Value, name: &str, skipped: &mut u32) -> Vec<T> {
    let Some(Value::Array(list)) = file.get(name) else { return vec![] };
    let mut good = Vec::with_capacity(list.len());
    for entry in list {
        match T::deserialize(entry) {
            Ok(entry) => good.push(entry),
            Err(_) => *skipped += 1,
        }
    }
    good
}

impl Store {
    /// One readable JSON file, one entry per line. Never contains API keys.
    pub fn export_all(&self) -> Result<String> {
        let settings = self.settings();
        let days = self.days("0000-01-01", "9999-12-31")?;
        let conn = self.lock();
        let mut out = format!(
            "{{\n\"talx\": {FORMAT},\n\"version\": \"{}\",\n\"exportedAt\": {},\n\"settings\": {}",
            env!("CARGO_PKG_VERSION"),
            now_ms(),
            serde_json::to_string(&settings)?,
        );
        list(&mut out, "words", words::all(&conn)?.into_iter().map(Ok))?;
        list(&mut out, "snippets", snippets::all(&conn)?.into_iter().map(Ok))?;
        list(&mut out, "styles", styles::all(&conn)?.into_iter().map(Ok))?;
        list(&mut out, "notes", all_ids(&conn, "notes")?.iter().map(|id| notes::read(&conn, id)))?;
        list(&mut out, "days", days.into_iter().map(Ok))?;
        list(
            &mut out,
            "dictations",
            all_ids(&conn, "dictations")?.iter().map(|id| dictations::read(&conn, id)),
        )?;
        out.push_str("\n}\n");
        Ok(out)
    }

    /// Merges; existing entries win. Settings are taken only when there are none yet, and
    /// recordings are not part of an export, so nothing claims to have one.
    pub fn import_all(&self, json: &str) -> Result<ImportReport> {
        let not_ours = || StoreError::Invalid("This file is not a Talx export.".into());
        let file: Value =
            serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|_| not_ours())?;
        let format = file.get("talx").and_then(Value::as_u64).ok_or_else(not_ours)?;
        if format > u64::from(FORMAT) {
            return Err(StoreError::Invalid(
                "This file comes from a newer Talx. Update Talx, then import it again.".into(),
            ));
        }

        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let mut skipped = 0;
        let mut added = 0;
        let mut count = |new: bool, skipped: &mut u32| if new { added += 1 } else { *skipped += 1 };

        for word in entries::<Word>(&file, "words", &mut skipped) {
            count(words::merge(&tx, &word)?, &mut skipped);
        }
        for snippet in entries::<Snippet>(&file, "snippets", &mut skipped) {
            count(snippets::merge(&tx, &snippet)?, &mut skipped);
        }
        for style in entries::<Style>(&file, "styles", &mut skipped) {
            // The built-in ones are in every file and always there already.
            if !style.built_in {
                count(styles::merge(&tx, &style)?, &mut skipped);
            }
        }
        for mut note in entries::<Note>(&file, "notes", &mut skipped) {
            let known = exists(&tx, "notes", &note.id)?;
            if !known {
                note.recordings.iter_mut().for_each(|r| r.has_audio = false);
                notes::add(&tx, &note)?;
            }
            count(!known, &mut skipped);
        }
        for mut detail in entries::<DictationDetail>(&file, "dictations", &mut skipped) {
            let known = exists(&tx, "dictations", &detail.dictation.id)?;
            if !known {
                detail.dictation.has_audio = false;
                if detail.dictation.status == DictationStatus::Pending {
                    detail.dictation.status = DictationStatus::Failed;
                }
                // The days in the file count these already.
                dictations::write_row(&tx, &detail, &Counted::of(&detail.dictation))?;
            }
            count(!known, &mut skipped);
        }
        for day in entries::<DayTotal>(&file, "days", &mut skipped) {
            add_day(&tx, &day)?;
        }
        if !settings::exist(&tx)? {
            if let Some(stored) = file.get("settings") {
                settings::write(&tx, &settings::parse(&stored.to_string()))?;
            }
        }
        tx.commit()?;
        Ok(ImportReport { added, skipped })
    }

    /// History, totals, notes, dictionary, snippets and own styles, leaving no trace of them in
    /// any file. Settings stay. The caller deletes recordings and keys.
    pub fn erase_everything(&self) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM dictations; DELETE FROM days; DELETE FROM note_recordings; DELETE FROM notes;
             DELETE FROM words; DELETE FROM snippets; DELETE FROM styles; DELETE FROM kv WHERE key <> 'settings';
             INSERT INTO dictations_fts (dictations_fts) VALUES ('rebuild');
             INSERT INTO notes_fts (notes_fts) VALUES ('rebuild');",
        )?;
        styles::create_built_in(&tx)?;
        tx.commit()?;
        conn.execute_batch("VACUUM")?;
        legacy::empty_log(&conn)?;
        self.delete_copies()
    }
}

fn exists(conn: &Connection, table: &str, id: &str) -> Result<bool> {
    let sql = format!("SELECT 1 FROM {table} WHERE id = ?1");
    Ok(conn.prepare_cached(&sql)?.query_row([id], |_| Ok(())).optional()?.is_some())
}

/// The larger total wins: importing the same file twice must not double a day.
fn add_day(conn: &Connection, day: &DayTotal) -> Result<()> {
    if day.date.parse::<chrono::NaiveDate>().is_err() {
        return Ok(());
    }
    let ms = i64::from(day.seconds) * 1000;
    let fits = stats::counts_for_pace(day.words, u32::try_from(ms).unwrap_or(u32::MAX));
    let pace = i64::from(fits);
    conn.prepare_cached(
        "INSERT INTO days (date, words, dictations, duration_ms, pace_words, pace_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (date) DO UPDATE SET words = excluded.words, dictations = excluded.dictations,
           duration_ms = excluded.duration_ms, pace_words = excluded.pace_words, pace_ms = excluded.pace_ms
         WHERE excluded.words > words",
    )?
    .execute(params![day.date, day.words, day.dictations, ms, i64::from(day.words) * pace, ms * pace])?;
    Ok(())
}
