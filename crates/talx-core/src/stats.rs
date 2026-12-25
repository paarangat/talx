//! The few numbers Talx shows, and the arithmetic behind them.

use crate::{DayTotal, Stats};

/// One finished dictation, as far as the statistics care.
#[derive(Clone, Copy, Debug)]
pub struct Spoken {
    pub created_at: i64,
    pub words: u32,
    pub duration_ms: u32,
}

/// `days` is ordered oldest first and has no entry for silent days. `today` is a local date.
/// `recent` holds the last 30 days, for the speaking pace.
pub fn stats(_days: &[DayTotal], _recent: &[Spoken], _today: &str, _typing_wpm: u32) -> Stats {
    todo!()
}
