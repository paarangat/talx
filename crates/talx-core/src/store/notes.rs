//! Notes and the recordings in them.

use super::{changed_one, search, Result, Store, StoreError, UNDO_WINDOW_MS};
use crate::*;
use rusqlite::types::Value;
use rusqlite::{params, Connection, OptionalExtension, Row};

const PREVIEW_CHARS: usize = 160;

fn recording(r: &Row) -> rusqlite::Result<NoteRecording> {
    Ok(NoteRecording {
        id: r.get(0)?,
        created_at: r.get(1)?,
        duration_ms: r.get(2)?,
        levels: r.get(3)?,
        has_audio: r.get(4)?,
        transcript: r.get(5)?,
    })
}

pub fn read(conn: &Connection, id: &str) -> Result<Note> {
    let mut note = conn
        .prepare_cached(
            "SELECT id, title, doc, markdown, created_at, updated_at, pinned FROM notes
             WHERE id = ?1 AND deleted_at IS NULL",
        )?
        .query_row([id], |r| {
            Ok(Note {
                id: r.get(0)?,
                title: r.get(1)?,
                doc: r.get(2)?,
                markdown: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
                pinned: r.get(6)?,
                recordings: vec![],
            })
        })
        .optional()?
        .ok_or(StoreError::NotFound)?;
    note.recordings = conn
        .prepare_cached(
            "SELECT id, created_at, duration_ms, levels, has_audio, transcript FROM note_recordings
             WHERE note_id = ?1 ORDER BY created_at, rowid",
        )?
        .query_map([id], recording)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(note)
}

pub fn add(conn: &Connection, n: &Note) -> Result<()> {
    conn.execute(
        "INSERT INTO notes (id, title, doc, markdown, created_at, updated_at, pinned) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![n.id, n.title, n.doc, n.markdown, n.created_at, n.updated_at, n.pinned],
    )?;
    n.recordings.iter().try_for_each(|r| add_recording(conn, &n.id, r))
}

fn add_recording(conn: &Connection, note_id: &str, r: &NoteRecording) -> Result<()> {
    conn.execute(
        "INSERT INTO note_recordings (id, note_id, created_at, duration_ms, levels, has_audio, transcript)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET note_id = excluded.note_id, created_at = excluded.created_at,
           duration_ms = excluded.duration_ms, levels = excluded.levels, has_audio = excluded.has_audio,
           transcript = excluded.transcript",
        params![r.id, note_id, r.created_at, r.duration_ms, r.levels, r.has_audio, r.transcript],
    )?;
    Ok(())
}

/// The first words of a note without Markdown signs, and without repeating the title.
fn preview(title: &str, markdown: &str) -> String {
    let mut out = String::new();
    for line in markdown.lines() {
        let mut line = line.trim().trim_start_matches(['#', '>', ' ']);
        for bullet in ["- [ ] ", "- [x] ", "- ", "* ", "+ "] {
            line = line.strip_prefix(bullet).unwrap_or(line);
        }
        let plain: String = line.replace("**", "").replace(['`', '\\'], "");
        let rule = plain.chars().all(|c| "-*_ ".contains(c));
        if rule || (out.is_empty() && plain == title.trim()) {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&plain);
        if out.chars().count() >= PREVIEW_CHARS {
            break;
        }
    }
    out.chars().take(PREVIEW_CHARS).collect()
}

impl Store {
    /// Pinned ones first, then the last changed.
    pub fn notes(&self, text: &str) -> Result<Vec<NoteSummary>> {
        let conn = self.lock();
        let mut values: Vec<Value> = Vec::new();
        let mut sql = "SELECT id, title, substr(markdown, 1, 2000), created_at, updated_at, pinned,
               (SELECT levels FROM note_recordings r WHERE r.note_id = notes.id ORDER BY r.created_at, r.rowid LIMIT 1)
             FROM notes WHERE deleted_at IS NULL"
            .to_string();
        search::plan_for(&conn, "notes", text)?.add_to("notes", ("title", "markdown"), &mut sql, &mut values);
        sql.push_str(" ORDER BY pinned DESC, updated_at DESC, row DESC");
        let mut select = conn.prepare_cached(&sql)?;
        let found = select
            .query_map(rusqlite::params_from_iter(values), |r| {
                let title: String = r.get(1)?;
                Ok(NoteSummary {
                    id: r.get(0)?,
                    preview: preview(&title, &r.get::<_, String>(2)?),
                    title,
                    created_at: r.get(3)?,
                    updated_at: r.get(4)?,
                    pinned: r.get(5)?,
                    levels: r.get::<_, Option<Vec<u8>>>(6)?.unwrap_or_default(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(found)
    }

    pub fn note(&self, id: &str) -> Result<Note> {
        read(&self.lock(), id)
    }

    pub fn create_note(&self, title: &str, doc: &str, markdown: &str) -> Result<Note> {
        let now = now_ms();
        let note = Note {
            id: new_id(),
            title: title.to_string(),
            doc: doc.to_string(),
            markdown: markdown.to_string(),
            created_at: now,
            updated_at: now,
            pinned: false,
            recordings: vec![],
        };
        add(&self.lock(), &note)?;
        Ok(note)
    }

    /// Opening a note and closing it again does not move it to the top.
    pub fn save_note(&self, n: &NoteSave) -> Result<Note> {
        let conn = self.lock();
        conn.execute(
            "UPDATE notes SET title = ?2, doc = ?3, markdown = ?4, updated_at = ?5
             WHERE id = ?1 AND deleted_at IS NULL AND (title <> ?2 OR doc <> ?3 OR markdown <> ?4)",
            params![n.id, n.title, n.doc, n.markdown, now_ms()],
        )?;
        read(&conn, &n.id)
    }

    pub fn pin_note(&self, id: &str, pinned: bool) -> Result<()> {
        changed_one(self.lock().execute("UPDATE notes SET pinned = ?2 WHERE id = ?1", params![id, pinned])?)
    }

    /// Hidden at once, erased by the next [`Store::sweep`] after ten minutes.
    pub fn delete_note(&self, id: &str) -> Result<()> {
        let sql = "UPDATE notes SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL";
        changed_one(self.lock().execute(sql, params![id, now_ms()])?)
    }

    pub fn restore_note(&self, id: &str) -> Result<()> {
        let sql =
            "UPDATE notes SET deleted_at = NULL WHERE id = ?1 AND (deleted_at IS NULL OR deleted_at > ?2)";
        changed_one(self.lock().execute(sql, params![id, now_ms() - UNDO_WINDOW_MS])?)
    }

    /// Adds a recording, or replaces the one with the same id.
    pub fn add_note_recording(&self, note_id: &str, r: &NoteRecording) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        changed_one(
            tx.execute("UPDATE notes SET updated_at = ?2 WHERE id = ?1", params![note_id, now_ms()])?,
        )?;
        add_recording(&tx, note_id, r)?;
        tx.commit()?;
        Ok(())
    }
}
