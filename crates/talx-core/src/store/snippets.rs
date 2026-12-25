//! Snippets: say a little, write a lot.

use super::{changed_one, Result, Store, StoreError};
use crate::text::words;
use crate::*;
use rusqlite::{params, Connection, Row};

fn snippet(r: &Row) -> rusqlite::Result<Snippet> {
    Ok(Snippet { id: r.get(0)?, say: r.get(1)?, write: r.get(2)?, uses: r.get(3)?, created_at: r.get(4)? })
}

pub fn all(conn: &Connection) -> Result<Vec<Snippet>> {
    let mut select = conn.prepare_cached(
        "SELECT id, say, write, uses, created_at FROM snippets ORDER BY say COLLATE NOCASE, id",
    )?;
    let snippets = select.query_map([], snippet)?.collect::<rusqlite::Result<_>>()?;
    Ok(snippets)
}

fn write(conn: &Connection, s: &Snippet) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO snippets (id, say, write, uses, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![s.id, s.say, s.write, s.uses, s.created_at],
    )?;
    Ok(())
}

/// For imports: a snippet with the same words to say is left as it is.
pub fn merge(conn: &Connection, s: &Snippet) -> Result<bool> {
    let existing = all(conn)?;
    if words(&s.say).is_empty()
        || s.write.is_empty()
        || existing.iter().any(|o| words(&o.say) == words(&s.say))
    {
        return Ok(false);
    }
    let taken = s.id.is_empty() || existing.iter().any(|o| o.id == s.id);
    write(conn, &Snippet { id: if taken { new_id() } else { s.id.clone() }, ..s.clone() })?;
    Ok(true)
}

impl Store {
    pub fn snippets(&self) -> Result<Vec<Snippet>> {
        all(&self.lock())
    }

    /// Empty id creates.
    pub fn save_snippet(&self, s: &Snippet) -> Result<Snippet> {
        let mut new = Snippet { say: s.say.split_whitespace().collect::<Vec<_>>().join(" "), ..s.clone() };
        if words(&new.say).is_empty() {
            return Err(StoreError::Invalid("Type the words you want to say.".into()));
        }
        if new.write.trim().is_empty() {
            return Err(StoreError::Invalid("Type the text Talx should write.".into()));
        }
        let conn = self.lock();
        let existing = all(&conn)?;
        if existing.iter().any(|o| o.id != s.id && words(&o.say) == words(&new.say)) {
            return Err(StoreError::Invalid(format!("You already have a snippet for \"{}\".", new.say)));
        }
        if let Some(old) = existing.iter().find(|o| o.id == s.id) {
            (new.uses, new.created_at) = (new.uses.max(old.uses), old.created_at);
        }
        if new.id.is_empty() {
            new.id = new_id();
        }
        if new.created_at == 0 {
            new.created_at = now_ms();
        }
        write(&conn, &new)?;
        Ok(new)
    }

    pub fn delete_snippet(&self, id: &str) -> Result<()> {
        changed_one(self.lock().execute("DELETE FROM snippets WHERE id = ?1", [id])?)
    }

    pub fn count_snippet_uses(&self, ids: &[String]) -> Result<()> {
        let conn = self.lock();
        let mut count = conn.prepare_cached("UPDATE snippets SET uses = uses + 1 WHERE id = ?1")?;
        ids.iter().try_for_each(|id| count.execute([id]).map(drop))?;
        Ok(())
    }
}
