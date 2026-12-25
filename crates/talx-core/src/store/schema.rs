//! Tables, and the steps from one version of them to the next.

use super::{legacy, styles, Result};
use rusqlite::Connection;

/// Raised by one for every step added to [`bring_up_to_date`].
const VERSION: i64 = 1;

/// `counted_*` remember what a dictation added to its day, so writing it again (a retry, a
/// second pass) corrects the day instead of counting twice. `edited_from` is the text before the
/// last hand edit, from which a word worth teaching is worked out.
const TABLES: &str = "
CREATE TABLE kv (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

CREATE TABLE dictations (
  row INTEGER PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  created_at INTEGER NOT NULL,
  deleted_at INTEGER,
  status TEXT NOT NULL,
  duration_ms INTEGER NOT NULL,
  words INTEGER NOT NULL,
  has_audio INTEGER NOT NULL,
  app_id TEXT,
  app_name TEXT,
  style_id TEXT,
  strength TEXT NOT NULL,
  engine TEXT NOT NULL,
  engine_place TEXT NOT NULL,
  language TEXT,
  delivery TEXT NOT NULL,
  note_id TEXT,
  problem TEXT,
  counted_day TEXT,
  counted_words INTEGER NOT NULL DEFAULT 0,
  counted_ms INTEGER NOT NULL DEFAULT 0,
  raw TEXT NOT NULL,
  text TEXT NOT NULL,
  edited_from TEXT,
  levels BLOB NOT NULL,
  marks TEXT NOT NULL,
  changes TEXT NOT NULL,
  guard TEXT
);
CREATE INDEX dictations_by_time ON dictations (created_at DESC, row DESC);
CREATE INDEX dictations_deleted ON dictations (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE INDEX dictations_pending ON dictations (status) WHERE status = 'pending';

CREATE TABLE days (
  date TEXT PRIMARY KEY,
  words INTEGER NOT NULL DEFAULT 0,
  dictations INTEGER NOT NULL DEFAULT 0,
  duration_ms INTEGER NOT NULL DEFAULT 0,
  pace_words INTEGER NOT NULL DEFAULT 0,
  pace_ms INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

CREATE TABLE notes (
  row INTEGER PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  title TEXT NOT NULL,
  doc TEXT NOT NULL,
  markdown TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  pinned INTEGER NOT NULL DEFAULT 0,
  deleted_at INTEGER
);
CREATE TABLE note_recordings (
  id TEXT PRIMARY KEY,
  note_id TEXT NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
  created_at INTEGER NOT NULL,
  duration_ms INTEGER NOT NULL,
  levels BLOB NOT NULL,
  has_audio INTEGER NOT NULL,
  transcript TEXT NOT NULL
);
CREATE INDEX recordings_by_note ON note_recordings (note_id, created_at);

CREATE TABLE words (
  id TEXT PRIMARY KEY,
  word TEXT NOT NULL,
  heard TEXT NOT NULL,
  learned INTEGER NOT NULL,
  uses INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE snippets (
  id TEXT PRIMARY KEY,
  say TEXT NOT NULL,
  write TEXT NOT NULL,
  uses INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE styles (
  id TEXT PRIMARY KEY,
  place INTEGER NOT NULL,
  json TEXT NOT NULL
);
";

/// A full-text index that follows its table through triggers. Vowel signs (Mn, Mc) belong to
/// words, or Hindi would fall apart into single letters.
fn index(table: &str, first: &str, second: &str) -> String {
    let fts = format!("{table}_fts");
    let remove = format!("INSERT INTO {fts} ({fts}, rowid, {first}, {second}) VALUES ('delete', old.row, old.{first}, old.{second});");
    let add =
        format!("INSERT INTO {fts} (rowid, {first}, {second}) VALUES (new.row, new.{first}, new.{second});");
    format!(
        "CREATE VIRTUAL TABLE {fts} USING fts5 ({first}, {second}, content = '{table}', content_rowid = 'row',
           tokenize = \"unicode61 remove_diacritics 2 categories 'L* N* Co Mn Mc'\", prefix = '2 3');
         INSERT INTO {fts} ({fts}, rank) VALUES ('secure-delete', 1);
         CREATE TRIGGER {table}_added AFTER INSERT ON {table} BEGIN {add} END;
         CREATE TRIGGER {table}_removed AFTER DELETE ON {table} BEGIN {remove} END;
         CREATE TRIGGER {table}_changed AFTER UPDATE OF {first}, {second} ON {table} BEGIN {remove} {add} END;"
    )
}

/// All steps run in one transaction: a crash half way leaves the old database untouched.
pub fn bring_up_to_date(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    // Zero, or a database from a newer Talx, which adds but never renames.
    if version >= VERSION {
        return Ok(());
    }
    let tx = conn.transaction()?;
    if version < 1 {
        tx.execute_batch(TABLES)?;
        tx.execute_batch(&index("dictations", "text", "raw"))?;
        tx.execute_batch(&index("notes", "title", "markdown"))?;
        styles::create_built_in(&tx)?;
        if legacy::is_old(&tx)? {
            legacy::carry_over(&tx)?;
        }
    }
    tx.pragma_update(None, "user_version", VERSION)?;
    tx.commit()?;
    Ok(())
}
