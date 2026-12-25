//! The personal dictionary.

use super::{changed_one, csv, Result, Store, StoreError};
use crate::text::fold;
use crate::*;
use rusqlite::{params, Connection, Row};

/// Longer entries are sentences; as dictionary words they would never match, or match wrongly.
const LONGEST: usize = 80;

const TALX_HEADER: &str = "word,heard\n";

/// A new entry that is only a spelling.
pub fn blank(word: &str) -> Word {
    Word { id: String::new(), word: word.to_string(), heard: vec![], learned: false, uses: 0, created_at: 0 }
}

fn word(r: &Row) -> rusqlite::Result<Word> {
    Ok(Word {
        id: r.get(0)?,
        word: r.get(1)?,
        heard: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
        learned: r.get(3)?,
        uses: r.get(4)?,
        created_at: r.get(5)?,
    })
}

pub fn all(conn: &Connection) -> Result<Vec<Word>> {
    let mut select = conn.prepare_cached(
        "SELECT id, word, heard, learned, uses, created_at FROM words ORDER BY word COLLATE NOCASE, id",
    )?;
    let words = select.query_map([], word)?.collect::<rusqlite::Result<_>>()?;
    Ok(words)
}

fn write(conn: &Connection, w: &Word) -> Result<()> {
    conn.prepare_cached(
        "INSERT OR REPLACE INTO words (id, word, heard, learned, uses, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?
    .execute(params![w.id, w.word, serde_json::to_string(&w.heard)?, w.learned, w.uses, w.created_at])?;
    Ok(())
}

fn remove(conn: &Connection, id: &str) -> Result<usize> {
    Ok(conn.prepare_cached("DELETE FROM words WHERE id = ?1")?.execute([id])?)
}

/// Adds variants not there yet. The word itself is none: its capitals are fixed anyway.
fn add_heard(to: &mut Word, more: &[String]) -> bool {
    let before = to.heard.len();
    for variant in more {
        let variant = variant.split_whitespace().collect::<Vec<_>>().join(" ");
        let known = |v: &String| fold(v) == fold(&variant);
        if !variant.is_empty()
            && variant.chars().count() <= LONGEST
            && fold(&variant) != fold(&to.word)
            && !to.heard.iter().any(known)
        {
            to.heard.push(variant);
        }
    }
    to.heard.len() > before
}

/// Saves with its id, or as a new entry. The same word twice becomes one entry, and something
/// heard leads to one word only: the latest wins.
fn save(conn: &Connection, w: &Word) -> Result<Word> {
    let spelling = w.word.split_whitespace().collect::<Vec<_>>().join(" ");
    if spelling.is_empty() {
        return Err(StoreError::Invalid("Type the word as it should be written.".into()));
    }
    if spelling.chars().count() > LONGEST {
        return Err(StoreError::Invalid(format!(
            "Keep it under {LONGEST} characters. Longer texts work better as a snippet."
        )));
    }
    let existing = all(conn)?;
    let mut new = Word { word: spelling, heard: vec![], ..w.clone() };
    if let Some(same_id) = existing.iter().find(|o| o.id == w.id) {
        new.created_at = same_id.created_at;
        new.uses = new.uses.max(same_id.uses);
    }
    add_heard(&mut new, &w.heard);
    let folded = fold(&new.word);
    for twin in existing.iter().filter(|o| fold(&o.word) == folded && o.id != w.id) {
        add_heard(&mut new, &twin.heard);
        new.uses = new.uses.max(twin.uses);
        new.learned &= twin.learned;
        if new.id.is_empty() {
            new.id = twin.id.clone();
            new.created_at = twin.created_at;
        } else {
            remove(conn, &twin.id)?;
        }
    }
    if new.id.is_empty() {
        new.id = new_id();
    }
    if new.created_at == 0 {
        new.created_at = now_ms();
    }
    for other in existing.iter().filter(|o| o.id != new.id && fold(&o.word) != folded) {
        let mut left = other.clone();
        left.heard.retain(|h| !new.heard.iter().any(|n| fold(n) == fold(h)));
        if left.heard.len() < other.heard.len() {
            write(conn, &left)?;
        }
    }
    write(conn, &new)?;
    Ok(new)
}

/// For imports: what is there already wins, only new spoken variants are added. Tells whether
/// anything changed.
pub fn merge(conn: &Connection, w: &Word) -> Result<bool> {
    let existing = all(conn)?;
    let mut fresh = w.clone();
    fresh.heard.retain(|h| {
        !existing.iter().any(|o| fold(&o.word) != fold(&w.word) && o.heard.iter().any(|x| fold(x) == fold(h)))
    });
    if let Some(twin) = existing.iter().find(|o| fold(&o.word) == fold(&w.word)) {
        let mut twin = twin.clone();
        let more = add_heard(&mut twin, &fresh.heard);
        if more {
            write(conn, &twin)?;
        }
        return Ok(more);
    }
    if existing.iter().any(|o| o.id == fresh.id) {
        fresh.id = String::new();
    }
    match save(conn, &fresh) {
        Ok(_) => Ok(true),
        Err(StoreError::Invalid(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Rows as (word, heard…), whichever way round the file has them.
///
/// Talx writes the word first, then what is heard. Wispr Flow writes the misspelling first,
/// then the correction, and no header. A header settles it; without one the column with the
/// capitals is the correct spelling, since engines write unknown names in lower case.
fn in_talx_order(mut rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    const WORD: &[&str] =
        &["word", "words", "term", "phrase", "correct", "correction", "to", "replacement", "spelling"];
    const HEARD: &[&str] =
        &["heard", "misspelling", "misspelled", "from", "wrong", "original", "sounds like"];
    let name = |row: &Vec<String>, at: usize| row.get(at).map(|f| f.to_lowercase()).unwrap_or_default();
    let Some(first) = rows.first() else { return rows };
    let (a, b) = (name(first, 0), name(first, 1));
    let is = |list: &[&str], s: &str| list.contains(&s);

    let heard_first = if is(HEARD, &a) && (is(WORD, &b) || b.is_empty()) {
        rows.remove(0);
        true
    } else if is(WORD, &a) && (is(HEARD, &b) || b.is_empty()) {
        rows.remove(0);
        false
    } else if rows.iter().any(|r| r.len() > 2) {
        false
    } else {
        let capitals = |s: &str| s.chars().filter(|c| c.is_uppercase()).count();
        let lead: i64 = rows
            .iter()
            .filter(|r| r.len() == 2 && !r[1].is_empty())
            .map(|r| (capitals(&r[1]) as i64 - capitals(&r[0]) as i64).signum())
            .sum();
        lead >= 0
    };
    if heard_first {
        rows.iter_mut()
            .filter(|r| r.len() == 2 && r.iter().all(|f| !f.is_empty()))
            .for_each(|r| r.swap(0, 1));
    }
    rows
}

impl Store {
    pub fn words(&self) -> Result<Vec<Word>> {
        all(&self.lock())
    }

    /// Empty id creates. The same word twice is merged, not duplicated.
    pub fn save_word(&self, w: &Word) -> Result<Word> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let saved = save(&tx, w)?;
        tx.commit()?;
        Ok(saved)
    }

    pub fn delete_word(&self, id: &str) -> Result<()> {
        changed_one(remove(&self.lock(), id)?)
    }

    /// Learned from a correction: from now on `heard` becomes `word`.
    pub fn teach_word(&self, heard: &str, word: &str) -> Result<Word> {
        self.save_word(&Word { heard: vec![heard.to_string()], learned: true, ..blank(word) })
    }

    pub fn count_word_uses(&self, ids: &[String]) -> Result<()> {
        let conn = self.lock();
        let mut count = conn.prepare_cached("UPDATE words SET uses = uses + 1 WHERE id = ?1")?;
        ids.iter().try_for_each(|id| count.execute([id]).map(drop))?;
        Ok(())
    }

    /// CSV: `word,heard,heard,…`. Accepts Wispr Flow and plain one-word-per-line files.
    pub fn import_words(&self, csv: &str) -> Result<ImportReport> {
        let mut report = ImportReport { added: 0, skipped: 0 };
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        for row in in_talx_order(csv::read(csv)) {
            let [word, heard @ ..] = row.as_slice() else { continue };
            if !word.is_empty() && merge(&tx, &Word { heard: heard.to_vec(), ..blank(word) })? {
                report.added += 1;
            } else {
                report.skipped += 1;
            }
        }
        tx.commit()?;
        Ok(report)
    }

    pub fn export_words(&self) -> Result<String> {
        let mut out = TALX_HEADER.to_string();
        for w in self.words()? {
            out.push_str(&csv::line(
                std::iter::once(w.word.as_str()).chain(w.heard.iter().map(String::as_str)),
            ));
        }
        Ok(out)
    }
}
