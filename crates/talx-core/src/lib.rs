//! Talx without any platform code: the types, the store, and everything that happens to
//! your words between hearing them and writing them down.

pub mod cleanup;
mod diff;
pub mod guard;
mod language;
pub mod marks;
pub mod prompt;
pub mod shortcuts;
pub mod spoken;
pub mod stats;
#[cfg(feature = "store")]
pub mod store;
mod text;
pub mod types;

pub use types::*;

/// A new id for anything stored.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Now, in unix milliseconds.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
