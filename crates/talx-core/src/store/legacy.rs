//! Databases from before 1.0: a `transcriptions` table, and settings with API keys in plain
//! text next to them.

use super::damaged::with_end;
use super::{dictations, name_of, settings, words, write_kv, OldKey, Result, Store};
use crate::*;
use rusqlite::types::Value;
use rusqlite::Connection;
use std::path::Path;

const BACKUP: &str = "talx.db.before-1.0";

/// Old key name, and the providers it belongs to today.
const OLD_KEYS: &[(&str, ProviderId)] = &[
    ("api_key:groq", ProviderId::Groq),
    ("api_key:llm_groq", ProviderId::Groq),
    ("api_key:soniox", ProviderId::Soniox),
    ("api_key:llm_openai", ProviderId::Openai),
];

pub fn is_old(conn: &Connection) -> Result<bool> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(version == 0 && (has_table(conn, "transcriptions")? || has_table(conn, "settings")?))
}

fn has_table(conn: &Connection, name: &str) -> Result<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)";
    Ok(conn.query_row(sql, [name], |r| r.get(0))?)
}

/// A finished copy under its final name, or nothing: a half-written copy must not pass for a
/// backup. An existing one is older and therefore the better original.
pub fn back_up(conn: &Connection, dir: &Path) -> Result<()> {
    let backup = dir.join(BACKUP);
    if backup.exists() {
        return Ok(());
    }
    let unfinished = dir.join(format!("{BACKUP}.part"));
    if unfinished.exists() {
        std::fs::remove_file(&unfinished)?;
    }
    conn.execute("VACUUM INTO ?1", [unfinished.to_string_lossy()])?;
    std::fs::rename(unfinished, backup)?;
    Ok(())
}

/// Moves everything into the new tables. A row that cannot be read any more keeps the others
/// from nothing: it stays in the backup and is skipped here.
pub fn carry_over(conn: &Connection) -> Result<()> {
    if has_table(conn, "transcriptions")? {
        let mut select = conn.prepare(
            "SELECT id, created_at, original_text, polished_text, word_count, duration_secs FROM transcriptions
             ORDER BY created_at",
        )?;
        let mut rows = select.query([])?;
        while let Some(row) = rows.next()? {
            let detail = dictation(
                text(row.get(0)?),
                number(row.get(1)?),
                text(row.get(2)?),
                text(row.get(3)?),
                number(row.get(5)?),
            );
            dictations::write(conn, &detail)?;
        }
        drop(rows);
        drop(select);
        conn.execute("DROP TABLE transcriptions", [])?;
    }
    if has_table(conn, "settings")? {
        let old: Vec<(String, String)> = conn
            .prepare("SELECT key, value FROM settings")?
            .query_map([], |r| Ok((text(r.get(0)?), text(r.get(1)?))))?
            .collect::<rusqlite::Result<_>>()?;
        carry_over_settings(conn, &old)?;
        conn.execute("DROP TABLE settings", [])?;
    }
    Ok(())
}

fn text(value: Value) -> String {
    match value {
        Value::Text(s) => s,
        Value::Integer(n) => n.to_string(),
        Value::Real(n) => n.to_string(),
        Value::Blob(b) => String::from_utf8_lossy(&b).into_owned(),
        Value::Null => String::new(),
    }
}

fn number(value: Value) -> i64 {
    match value {
        Value::Integer(n) => n,
        Value::Real(n) => n as i64,
        Value::Text(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn dictation(id: String, created_at: i64, heard: String, polished: String, seconds: i64) -> DictationDetail {
    // Where polishing failed the old version left the second text empty.
    let written = if polished.trim().is_empty() { heard.clone() } else { polished };
    let (marks, changes) = marks::compare(&heard, &written);
    let strength = if heard == written { Strength::Off } else { Strength::Medium };
    DictationDetail {
        dictation: Dictation {
            id: if id.is_empty() { new_id() } else { id },
            created_at,
            duration_ms: u32::try_from(seconds.max(0).saturating_mul(1000)).unwrap_or(u32::MAX),
            words: cleanup::count_words(&written),
            raw: heard,
            text: written,
            status: DictationStatus::Done,
            problem: None,
            app: None,
            style_id: None,
            strength,
            // The old version did not write down which engine it used.
            engine: String::new(),
            engine_place: Place::Cloud,
            language: None,
            delivery: Delivery::Pasted,
            levels: vec![],
            has_audio: false,
            note_id: None,
        },
        marks,
        changes,
        guard: None,
    }
}

/// Only what still means the same. The rest of the old settings lived in the web view.
fn carry_over_settings(conn: &Connection, old: &[(String, String)]) -> Result<()> {
    let find = |key: &str| old.iter().find(|(k, _)| k == key).map(|(_, v)| v.trim()).filter(|v| !v.is_empty());
    let mut new = Settings::default();

    if let Some(code) = find("talx:language") {
        // "hi+en" was the old way of saying "work it out".
        if code.len() <= 3 && code.chars().all(|c| c.is_ascii_lowercase()) {
            new.speech.languages = vec![code.to_string()];
        }
    }
    if let Some(value) = find("talx:restore-clipboard") {
        new.output.restore_clipboard = value != "false";
    }
    new.capture.microphone = find("talx:input-device").filter(|d| *d != "default").map(str::to_string);

    let keys: Vec<(ProviderId, &str)> =
        OLD_KEYS.iter().filter_map(|(name, provider)| Some((*provider, find(name)?))).collect();
    // Whoever had a key dictated through that provider, and expects it to keep working.
    if let Some(speech) = [("api_key:groq", ProviderId::Groq), ("api_key:soniox", ProviderId::Soniox)]
        .into_iter()
        .find_map(|(name, provider)| find(name).map(|_| provider))
    {
        new.speech.place = Place::Cloud;
        new.speech.cloud_provider = speech;
    }
    new.writing.provider = [("api_key:llm_groq", ProviderId::Groq), ("api_key:llm_openai", ProviderId::Openai)]
        .into_iter()
        .find_map(|(name, provider)| find(name).map(|_| provider));
    settings::write(conn, &new)?;

    for (provider, key) in keys.iter().rev() {
        // Reversed, so the key for speech is the one that stays when a provider had two.
        write_kv(conn, &format!("old_key:{}", name_of(provider)?), key)?;
    }
    if let Some(list) = find("talx:dictionary").and_then(|v| serde_json::from_str::<Vec<serde_json::Value>>(v).ok()) {
        for word in list.iter().filter_map(|w| w.as_str()).filter(|w| !w.trim().is_empty()) {
            words::merge(conn, &words::blank(word.trim()))?;
        }
    }
    Ok(())
}

impl Store {
    pub fn old_keys(&self) -> Result<Vec<OldKey>> {
        let conn = self.lock();
        let mut select = conn.prepare("SELECT substr(key, 9), value FROM kv WHERE key LIKE 'old\\_key:%' ESCAPE '\\'")?;
        let rows = select.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut keys = Vec::new();
        for row in rows {
            let (name, key) = row?;
            if let Ok(provider) = serde_json::from_value(serde_json::Value::String(name)) {
                keys.push(OldKey { provider, key });
            }
        }
        Ok(keys)
    }

    /// Removes the keys from the database, its log and the backup of the old database, so that
    /// the keychain is the only place left.
    pub fn forget_old_keys(&self) -> Result<()> {
        let conn = self.lock();
        conn.execute("DELETE FROM kv WHERE key LIKE 'old\\_key:%' ESCAPE '\\'", [])?;
        // Dropping the old table freed its pages without overwriting them all.
        conn.execute_batch("VACUUM")?;
        empty_log(&conn)?;
        if let Some(backup) = self.dir.as_ref().map(|d| d.join(BACKUP)).filter(|b| b.exists()) {
            let old = Connection::open(&backup)?;
            old.query_row("PRAGMA secure_delete = ON", [], |_| Ok(()))?;
            if has_table(&old, "settings")? {
                old.execute("DELETE FROM settings WHERE key LIKE 'api\\_key:%' ESCAPE '\\'", [])?;
                old.execute_batch("VACUUM")?;
            }
        }
        Ok(())
    }

    /// Deletes the copies of earlier databases, for "erase everything".
    pub(super) fn delete_copies(&self) -> Result<()> {
        let Some(dir) = &self.dir else { return Ok(()) };
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if name.starts_with(BACKUP) || name.starts_with(&format!("{}.damaged-", super::FILE)) {
                std::fs::remove_file(&path)?;
            }
        }
        Ok(())
    }
}

/// Writes the log into the database and cuts it to nothing.
pub(super) fn empty_log(conn: &Connection) -> Result<()> {
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(())
}

#[cfg(test)]
pub(super) fn backup_files(dir: &Path) -> [std::path::PathBuf; 2] {
    [dir.join(BACKUP), with_end(&dir.join(BACKUP), "-wal")]
}
