//! The history.

use super::totals::Counted;
use super::{changed_one, name_of, named, search, Result, Store, StoreError, UNDO_WINDOW_MS};
use crate::*;
use rusqlite::types::Value;
use rusqlite::{named_params, params, Connection, OptionalExtension, Row};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Everything but the marks, which only the detail view needs.
const COLUMNS: &str =
    "id, created_at, duration_ms, raw, text, words, status, problem, app_id, app_name, style_id,
    strength, engine, engine_place, language, delivery, levels, has_audio, note_id";

fn dictation(r: &Row) -> rusqlite::Result<Dictation> {
    let text = |name: &str| r.get::<_, String>(name);
    let app_id: Option<String> = r.get("app_id")?;
    let app_name: Option<String> = r.get("app_name")?;
    Ok(Dictation {
        id: text("id")?,
        created_at: r.get("created_at")?,
        duration_ms: r.get("duration_ms")?,
        raw: text("raw")?,
        text: text("text")?,
        words: r.get("words")?,
        status: named(&text("status")?, DictationStatus::Done),
        problem: r.get::<_, Option<String>>("problem")?.and_then(|p| serde_json::from_str(&p).ok()),
        app: app_id.map(|id| AppRef { name: app_name.unwrap_or_else(|| id.clone()), id }),
        style_id: r.get("style_id")?,
        strength: named(&text("strength")?, Strength::Light),
        engine: text("engine")?,
        engine_place: named(&text("engine_place")?, Place::Device),
        language: r.get("language")?,
        delivery: named(&text("delivery")?, Delivery::Nowhere),
        levels: r.get("levels")?,
        has_audio: r.get("has_audio")?,
        note_id: r.get("note_id")?,
    })
}

fn detail(r: &Row) -> rusqlite::Result<DictationDetail> {
    let dictation = dictation(r)?;
    let marks: Option<Vec<Mark>> = serde_json::from_str(&r.get::<_, String>("marks")?).ok();
    let changes: Option<Vec<Change>> = serde_json::from_str(&r.get::<_, String>("changes")?).ok();
    let (marks, changes) = match (marks, changes) {
        (Some(m), Some(c)) => (m, c),
        _ => marks::compare(&dictation.raw, &dictation.text),
    };
    Ok(DictationDetail { dictation, marks, changes, guard: r.get("guard")? })
}

pub fn read(conn: &Connection, id: &str) -> Result<DictationDetail> {
    conn.prepare_cached(&format!(
        "SELECT {COLUMNS}, marks, changes, guard FROM dictations WHERE id = ?1 AND deleted_at IS NULL"
    ))?
    .query_row([id], detail)
    .optional()?
    .ok_or(StoreError::NotFound)
}

/// Inserts or replaces, and keeps the day's total right either way.
pub fn write(conn: &Connection, d: &DictationDetail) -> Result<()> {
    let before = conn
        .prepare_cached("SELECT counted_day, counted_words, counted_ms FROM dictations WHERE id = ?1")?
        .query_row([&d.dictation.id], |r| Ok(Counted { day: r.get(0)?, words: r.get(1)?, ms: r.get(2)? }))
        .optional()?
        .unwrap_or_default();
    let now = Counted::of(&d.dictation);
    if before != now {
        before.add_to_day(conn, -1)?;
        now.add_to_day(conn, 1)?;
    }
    write_row(conn, d, &now)
}

pub fn write_row(conn: &Connection, detail: &DictationDetail, counted: &Counted) -> Result<()> {
    let d = &detail.dictation;
    conn.prepare_cached(
        "INSERT INTO dictations (id, created_at, duration_ms, raw, text, words, status, problem, app_id, app_name,
           style_id, strength, engine, engine_place, language, delivery, levels, has_audio, note_id, marks, changes,
           guard, counted_day, counted_words, counted_ms)
         VALUES (:id, :created_at, :duration_ms, :raw, :text, :words, :status, :problem, :app_id, :app_name,
           :style_id, :strength, :engine, :engine_place, :language, :delivery, :levels, :has_audio, :note_id, :marks,
           :changes, :guard, :counted_day, :counted_words, :counted_ms)
         ON CONFLICT (id) DO UPDATE SET created_at = excluded.created_at, duration_ms = excluded.duration_ms,
           raw = excluded.raw, text = excluded.text, words = excluded.words, status = excluded.status,
           problem = excluded.problem, app_id = excluded.app_id, app_name = excluded.app_name,
           style_id = excluded.style_id, strength = excluded.strength, engine = excluded.engine,
           engine_place = excluded.engine_place, language = excluded.language, delivery = excluded.delivery,
           levels = excluded.levels, has_audio = excluded.has_audio, note_id = excluded.note_id,
           marks = excluded.marks, changes = excluded.changes, guard = excluded.guard, edited_from = NULL,
           counted_day = excluded.counted_day, counted_words = excluded.counted_words,
           counted_ms = excluded.counted_ms",
    )?
    .execute(named_params! {
        ":id": d.id,
        ":created_at": d.created_at,
        ":duration_ms": d.duration_ms,
        ":raw": d.raw,
        ":text": d.text,
        ":words": d.words,
        ":status": name_of(&d.status)?,
        ":problem": d.problem.as_ref().map(serde_json::to_string).transpose()?,
        ":app_id": d.app.as_ref().map(|a| &a.id),
        ":app_name": d.app.as_ref().map(|a| &a.name),
        ":style_id": d.style_id,
        ":strength": name_of(&d.strength)?,
        ":engine": d.engine,
        ":engine_place": name_of(&d.engine_place)?,
        ":language": d.language,
        ":delivery": name_of(&d.delivery)?,
        ":levels": d.levels,
        ":has_audio": d.has_audio,
        ":note_id": d.note_id,
        ":marks": serde_json::to_string(&detail.marks)?,
        ":changes": serde_json::to_string(&detail.changes)?,
        ":guard": detail.guard,
        ":counted_day": counted.day,
        ":counted_words": counted.words,
        ":counted_ms": counted.ms,
    })?;
    Ok(())
}

/// Stores a new text and its marks. What was spoken that day stays what it was.
fn rewrite(conn: &Connection, d: &DictationDetail, edited_from: Option<&str>) -> Result<()> {
    let sql = "UPDATE dictations SET text = ?2, words = ?3, marks = ?4, changes = ?5, edited_from = ?6 WHERE id = ?1";
    conn.prepare_cached(sql)?.execute(params![
        d.dictation.id,
        d.dictation.text,
        d.dictation.words,
        serde_json::to_string(&d.marks)?,
        serde_json::to_string(&d.changes)?,
        edited_from,
    ])?;
    Ok(())
}

/// The oldest moment a retention rule still keeps; `None` keeps everything.
fn history_cutoff(rule: HistoryRetention, now: i64) -> Option<i64> {
    let days = match rule {
        HistoryRetention::Forever => return None,
        HistoryRetention::Days90 => 90,
        HistoryRetention::Days30 => 30,
        HistoryRetention::Days7 => 7,
        HistoryRetention::Day1 => 1,
        HistoryRetention::Nothing => return Some(i64::MAX),
    };
    Some(now - days * DAY_MS)
}

fn audio_cutoff(rule: AudioRetention, now: i64) -> Option<i64> {
    match rule {
        AudioRetention::Forever => None,
        AudioRetention::UntilWritten => Some(i64::MAX),
        AudioRetention::Days7 => Some(now - 7 * DAY_MS),
        AudioRetention::Days30 => Some(now - 30 * DAY_MS),
    }
}

fn ids(conn: &Connection, sql: &str, values: &[&dyn rusqlite::ToSql]) -> Result<Vec<String>> {
    Ok(conn.prepare_cached(sql)?.query_map(values, |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
}

impl Store {
    /// Inserts or replaces.
    pub fn put_dictation(&self, d: &DictationDetail) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        write(&tx, d)?;
        tx.commit()?;
        Ok(())
    }

    pub fn dictation(&self, id: &str) -> Result<DictationDetail> {
        read(&self.lock(), id)
    }

    /// Newest first.
    pub fn dictations(&self, q: &DictationQuery) -> Result<Vec<Dictation>> {
        let conn = self.lock();
        let mut values: Vec<Value> = Vec::new();
        // Walking the time index newest first and asking "is it a match?" beats sorting all
        // matches of a common word.
        let mut sql = format!(
            "SELECT {COLUMNS} FROM dictations INDEXED BY dictations_by_time WHERE deleted_at IS NULL"
        );
        for (limit, sign) in [(q.before, "<"), (q.since, ">=")] {
            if let Some(at) = limit {
                values.push(at.into());
                sql.push_str(&format!(" AND created_at {sign} ?{}", values.len()));
            }
        }
        search::plan_for(&conn, "dictations", &q.text)?.add_to(
            "dictations",
            ("text", "raw"),
            &mut sql,
            &mut values,
        );
        values.push(i64::from(q.limit).into());
        sql.push_str(&format!(" ORDER BY created_at DESC, row DESC LIMIT ?{}", values.len()));
        let mut select = conn.prepare_cached(&sql)?;
        let found = select
            .query_map(rusqlite::params_from_iter(values), dictation)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(found)
    }

    /// The newest one with words in it: what "paste last" pastes.
    pub fn last_dictation(&self) -> Result<Option<Dictation>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM dictations INDEXED BY dictations_by_time
             WHERE deleted_at IS NULL AND status = 'done' AND text <> '' ORDER BY created_at DESC, row DESC LIMIT 1"
        );
        Ok(self.lock().prepare_cached(&sql)?.query_row([], dictation).optional()?)
    }

    /// Rows left `Pending` by a crash.
    pub fn pending_dictations(&self) -> Result<Vec<Dictation>> {
        let conn = self.lock();
        let mut select = conn.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM dictations WHERE status = 'pending' AND deleted_at IS NULL ORDER BY created_at"
        ))?;
        let found = select.query_map([], dictation)?.collect::<rusqlite::Result<_>>()?;
        Ok(found)
    }

    /// Puts one change back. Asking twice for the same one does no harm.
    pub fn put_back(&self, id: &str, change_id: u32) -> Result<DictationDetail> {
        let conn = self.lock();
        let mut d = read(&conn, id)?;
        let (text, marks, changes) = marks::put_back(&d.marks, &d.changes, change_id);
        d.dictation.words = cleanup::count_words(&text);
        d.dictation.text = text;
        (d.marks, d.changes) = (marks, changes);
        rewrite(&conn, &d, None)?;
        Ok(d)
    }

    /// A hand edit. Marks are worked out again; a one-word swap is reported by
    /// [`Store::suggest_word`].
    pub fn set_dictation_text(&self, id: &str, text: &str) -> Result<DictationDetail> {
        let conn = self.lock();
        let mut d = read(&conn, id)?;
        let before = std::mem::replace(&mut d.dictation.text, text.to_string());
        d.dictation.words = cleanup::count_words(text);
        (d.marks, d.changes) = marks::compare(&d.dictation.raw, text);
        rewrite(&conn, &d, Some(&before))?;
        Ok(d)
    }

    /// When the last hand edit swapped one name or term for another that the dictionary does not
    /// know yet: (what was there, what it became), ready for [`Store::teach_word`].
    pub fn suggest_word(&self, id: &str) -> Result<Option<(String, String)>> {
        let edit: Option<(Option<String>, String)> = self
            .lock()
            .query_row(
                "SELECT edited_from, text FROM dictations WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((Some(before), after)) = edit else { return Ok(None) };
        let Some((heard, word)) = marks::one_swap(&before, &after) else { return Ok(None) };
        let known = self.words()?.iter().any(|w| {
            w.word == word
                && (text::fold(&heard) == text::fold(&word)
                    || w.heard.iter().any(|h| text::fold(h) == text::fold(&heard)))
        });
        Ok((!known).then_some((heard, word)))
    }

    /// Hidden at once, erased with their audio by the next [`Store::sweep`] after ten minutes.
    pub fn delete_dictations(&self, ids: &[String]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        for id in ids {
            tx.prepare_cached("UPDATE dictations SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL")?
                .execute(params![id, now_ms()])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn restore_dictations(&self, ids: &[String]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        for id in ids {
            tx.prepare_cached("UPDATE dictations SET deleted_at = NULL WHERE id = ?1 AND deleted_at > ?2")?
                .execute(params![id, now_ms() - UNDO_WINDOW_MS])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Erases the words at once and for good. The next [`Store::sweep`] names the audio files.
    /// A recording that is still being worked on stays, or its words would be lost unread.
    pub fn clear_history(&self) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM dictations WHERE status <> 'pending' AND has_audio = 0", [])?;
        tx.execute(
            "UPDATE dictations SET deleted_at = 0, raw = '', text = '', marks = '[]', changes = '[]', levels = x'',
               problem = NULL, app_id = NULL, app_name = NULL, edited_from = NULL
             WHERE status <> 'pending'",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Dictations and note recordings alike.
    pub fn set_has_audio(&self, id: &str, has: bool) -> Result<()> {
        let conn = self.lock();
        let rows = conn.execute("UPDATE dictations SET has_audio = ?2 WHERE id = ?1", params![id, has])?
            + conn.execute("UPDATE note_recordings SET has_audio = ?2 WHERE id = ?1", params![id, has])?;
        changed_one(rows)
    }

    /// Applies retention. Returns ids whose audio file the caller must delete. Daily totals
    /// survive, so the year view and streak do not shrink.
    ///
    /// Two things are kept longer than asked, because words must not get lost: recordings still
    /// waiting for their words, always; and failed ones for a day when no history is kept.
    pub fn sweep(&self, privacy: &PrivacySettings, now_ms: i64) -> Result<Vec<String>> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let mut audio = Vec::new();

        let gone = now_ms - UNDO_WINDOW_MS;
        audio.extend(ids(
            &tx,
            "SELECT r.id FROM note_recordings r JOIN notes n ON n.id = r.note_id WHERE n.deleted_at <= ?1 AND r.has_audio",
            &[&gone],
        )?);
        tx.execute("DELETE FROM notes WHERE deleted_at <= ?1", [gone])?;
        audio.extend(ids(&tx, "SELECT id FROM dictations WHERE deleted_at <= ?1 AND has_audio", &[&gone])?);
        tx.execute("DELETE FROM dictations WHERE deleted_at <= ?1", [gone])?;

        if let Some(cutoff) = history_cutoff(privacy.history, now_ms) {
            let failed = cutoff.min(now_ms - DAY_MS);
            let old = "deleted_at IS NULL AND status <> 'pending'
                       AND created_at < CASE status WHEN 'failed' THEN ?2 ELSE ?1 END";
            audio.extend(ids(
                &tx,
                &format!("SELECT id FROM dictations WHERE {old} AND has_audio"),
                &[&cutoff, &failed],
            )?);
            tx.execute(&format!("DELETE FROM dictations WHERE {old}"), [cutoff, failed])?;
        }

        if let Some(cutoff) = audio_cutoff(privacy.audio, now_ms) {
            let waiting = if privacy.audio == AudioRetention::UntilWritten {
                "'pending', 'failed'"
            } else {
                "'pending'"
            };
            let old = format!("has_audio AND created_at < ?1 AND status NOT IN ({waiting})");
            audio.extend(ids(&tx, &format!("SELECT id FROM dictations WHERE {old}"), &[&cutoff])?);
            tx.execute(&format!("UPDATE dictations SET has_audio = 0 WHERE {old}"), [cutoff])?;
            // An empty transcript means the words of this recording are not safe yet.
            let written =
                if privacy.audio == AudioRetention::UntilWritten { " AND transcript <> ''" } else { "" };
            let old = format!("has_audio AND created_at < ?1{written}");
            audio.extend(ids(&tx, &format!("SELECT id FROM note_recordings WHERE {old}"), &[&cutoff])?);
            tx.execute(&format!("UPDATE note_recordings SET has_audio = 0 WHERE {old}"), [cutoff])?;
        }

        // A recording made for a note may be in both tables under one id; its file goes when
        // neither needs it.
        let mut still_needed = tx.prepare(
            "SELECT EXISTS (SELECT 1 FROM dictations WHERE id = ?1 AND has_audio)
                 OR EXISTS (SELECT 1 FROM note_recordings WHERE id = ?1 AND has_audio)",
        )?;
        let mut unused = Vec::new();
        for id in audio {
            if !unused.contains(&id) && !still_needed.query_row([&id], |r| r.get::<_, bool>(0))? {
                unused.push(id);
            }
        }
        drop(still_needed);
        tx.commit()?;
        Ok(unused)
    }
}
