//! What happens when the database file is damaged: it is moved aside, never deleted, and a new
//! one is started with everything that can still be read.

use super::{write_kv, Result, StoreError};
use rusqlite::{Connection, ErrorCode};
use std::path::{Path, PathBuf};

pub fn is_damage(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Sql(rusqlite::Error::SqliteFailure(e, _))
            if matches!(e.code, ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
    )
}

/// Fails with a damage error when the file cannot be trusted. Reading the table list catches a
/// broken header; the quick check catches broken pages, and takes well under a second even for
/// years of dictation.
pub fn probe(conn: &Connection) -> Result<()> {
    let verdict: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if verdict == "ok" {
        return Ok(());
    }
    let corrupt = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CORRUPT);
    Err(StoreError::Sql(rusqlite::Error::SqliteFailure(corrupt, None)))
}

pub fn start_again(path: &Path, open: impl Fn(&Path) -> Result<Connection>) -> Result<Connection> {
    let aside = path.with_file_name(format!("{}.damaged-{}", super::FILE, crate::now_ms()));
    // The log holds the newest changes; it must travel with its database.
    for end in ["", "-wal", "-shm"] {
        let from = with_end(path, end);
        if from.exists() {
            std::fs::rename(&from, with_end(&aside, end))?;
        }
    }
    log::warn!("The database was damaged and has been moved aside; starting a new one");
    let conn = open(path)?;
    let saved = salvage(&conn, &aside);
    log::warn!("Carried over {saved} rows from the damaged database");
    let name = aside.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    write_kv(&conn, "meta:damaged", &name)?;
    Ok(conn)
}

pub fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    PathBuf::from(name)
}

/// Copies row by row, so one unreadable page costs only the rows on it.
fn salvage(new: &Connection, aside: &Path) -> usize {
    let Ok(old) = Connection::open(aside) else { return 0 };
    let mut saved = 0;
    for table in ["kv", "days", "notes", "note_recordings", "words", "snippets", "styles", "dictations"] {
        // Built-in styles exist already; the person's own version of them wins.
        saved += copy_table(&old, new, table).unwrap_or(0);
    }
    saved
}

fn copy_table(old: &Connection, new: &Connection, table: &str) -> rusqlite::Result<usize> {
    let columns: Vec<String> = new
        .prepare(&format!("SELECT name FROM pragma_table_info('{table}')"))?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let marks: Vec<String> = (1..=columns.len()).map(|n| format!("?{n}")).collect();
    let list = columns.join(", ");
    let mut insert =
        new.prepare(&format!("INSERT OR REPLACE INTO {table} ({list}) VALUES ({})", marks.join(", ")))?;
    let mut saved = 0;
    // From both ends: a scan stops at the first broken page, and the rows behind it are still
    // good when read backwards.
    for order in ["ASC", "DESC"] {
        let key = &columns[0];
        let mut select = old.prepare(&format!("SELECT {list} FROM {table} ORDER BY {key} {order}"))?;
        let mut rows = select.query([])?;
        while let Ok(Some(row)) = rows.next() {
            let values: rusqlite::Result<Vec<rusqlite::types::Value>> =
                (0..columns.len()).map(|i| row.get(i)).collect();
            if let Ok(values) = values {
                saved += insert.execute(rusqlite::params_from_iter(values)).unwrap_or(0);
            }
        }
        if rows_complete(old, table, saved) {
            break;
        }
    }
    Ok(saved)
}

fn rows_complete(old: &Connection, table: &str, saved: usize) -> bool {
    old.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get::<_, i64>(0))
        .is_ok_and(|n| n <= saved as i64)
}
