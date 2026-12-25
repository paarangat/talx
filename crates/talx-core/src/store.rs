//! SQLite storage. One file, `talx.db`, in the app's data folder. Cloning is cheap.

mod csv;
mod damaged;
mod dictations;
mod legacy;
mod notes;
mod schema;
mod search;
mod settings;
mod snippets;
mod styles;
mod totals;
mod transfer;
mod words;

#[cfg(test)]
mod tests;

use crate::ProviderId;
use parking_lot::{Mutex, MutexGuard};
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const FILE: &str = "talx.db";

/// How long a deleted entry can be brought back.
pub const UNDO_WINDOW_MS: i64 = 10 * 60 * 1000;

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
#[derive(Clone)]
pub struct OldKey {
    pub provider: ProviderId,
    pub key: String,
}

/// By hand, so that a key never reaches a log through `{:?}`.
impl std::fmt::Debug for OldKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OldKey").field("provider", &self.provider).finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Store {
    conn: Arc<Mutex<Connection>>,
    /// `None` for a store in memory.
    dir: Option<PathBuf>,
}

impl Store {
    /// Opens or creates `dir/talx.db`, brings an older database up to date without losing
    /// anything, and creates the built-in styles. A damaged file is moved aside, whatever can
    /// still be read is carried over, and [`Store::meta`] `"damaged"` names the old file.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        let conn = match Self::try_open(&path, dir) {
            Err(e) if damaged::is_damage(&e) => damaged::start_again(&path, |p| Self::try_open(p, dir))?,
            other => other?,
        };
        Ok(Self { conn: Arc::new(Mutex::new(conn)), dir: Some(dir.to_path_buf()) })
    }

    pub fn open_in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        prepare(&conn)?;
        schema::bring_up_to_date(&mut conn)?;
        Ok(Self { conn: Arc::new(Mutex::new(conn)), dir: None })
    }

    fn try_open(path: &Path, dir: &Path) -> Result<Connection> {
        let mut conn = Connection::open(path)?;
        prepare(&conn)?;
        damaged::probe(&conn)?;
        if legacy::is_old(&conn)? {
            legacy::back_up(&conn, dir)?;
        }
        schema::bring_up_to_date(&mut conn)?;
        Ok(conn)
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock()
    }

    /// Small values that are not settings: window position, "last version seen".
    pub fn meta(&self, key: &str) -> Option<String> {
        read_kv(&self.lock(), &format!("meta:{key}")).ok().flatten()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        write_kv(&self.lock(), &format!("meta:{key}"), value)
    }
}

fn prepare(conn: &Connection) -> Result<()> {
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    // Answers with the mode in use, and memory databases stay as they are.
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    // FULL: a dictation that was reported as saved survives a power cut.
    // secure_delete: deleted words are overwritten, not just unlinked.
    conn.execute_batch(
        "PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;",
    )?;
    conn.query_row("PRAGMA secure_delete = ON", [], |_| Ok(()))?;
    conn.set_prepared_statement_cache_capacity(64);
    Ok(())
}

fn read_kv(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn.prepare_cached("SELECT value FROM kv WHERE key = ?1")?.query_row([key], |r| r.get(0)).optional()?)
}

fn write_kv(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.prepare_cached("INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value")?
        .execute([key, value])?;
    Ok(())
}

/// The wire name of an enum value ("untilWritten"), which is also how it is stored.
fn name_of<T: Serialize>(value: &T) -> Result<String> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(name) => Ok(name),
        other => Ok(other.to_string()),
    }
}

/// Reads a stored name back; an unknown one, from a newer version say, becomes `otherwise`.
fn named<T: DeserializeOwned>(name: &str, otherwise: T) -> T {
    serde_json::from_value(serde_json::Value::String(name.to_string())).unwrap_or(otherwise)
}

/// "?1, ?2, …" for `IN (…)`.
fn placeholders(count: usize) -> String {
    (1..=count).map(|n| format!("?{n}")).collect::<Vec<_>>().join(", ")
}

fn changed_one(rows: usize) -> Result<()> {
    if rows == 0 {
        Err(StoreError::NotFound)
    } else {
        Ok(())
    }
}
