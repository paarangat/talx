//! Daily totals. Kept apart from the dictations, so deleting history does not shrink a year.

use super::{Result, Store};
use crate::stats::{self, Spoken};
use crate::{DayTotal, Dictation, DictationStatus, Stats};
use chrono::{Days, Local, NaiveDate, TimeZone};
use rusqlite::{params, Connection, Row};

const PACE_DAYS: u64 = 30;

/// What one dictation adds to its day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counted {
    pub day: Option<String>,
    pub words: u32,
    pub ms: u32,
}

pub fn local_day(ms: i64) -> Option<String> {
    Some(Local.timestamp_millis_opt(ms).earliest()?.date_naive().to_string())
}

impl Counted {
    pub fn of(d: &Dictation) -> Self {
        if d.status != DictationStatus::Done || d.words == 0 {
            return Self::default();
        }
        Counted { day: local_day(d.created_at), words: d.words, ms: d.duration_ms }
    }

    pub fn add_to_day(&self, conn: &Connection, sign: i64) -> Result<()> {
        let Some(day) = &self.day else { return Ok(()) };
        let (words, ms) = (i64::from(self.words) * sign, i64::from(self.ms) * sign);
        let pace = i64::from(stats::counts_for_pace(self.words, self.ms));
        conn.prepare_cached(
            "INSERT INTO days (date, words, dictations, duration_ms, pace_words, pace_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (date) DO UPDATE SET
               words = max(0, words + excluded.words),
               dictations = max(0, dictations + excluded.dictations),
               duration_ms = max(0, duration_ms + excluded.duration_ms),
               pace_words = max(0, pace_words + excluded.pace_words),
               pace_ms = max(0, pace_ms + excluded.pace_ms)",
        )?
        .execute(params![day, words, sign, ms, words * pace, ms * pace])?;
        Ok(())
    }
}

fn day(r: &Row) -> rusqlite::Result<DayTotal> {
    Ok(DayTotal {
        date: r.get(0)?,
        words: r.get(1)?,
        dictations: r.get(2)?,
        seconds: u32::try_from((r.get::<_, i64>(3)? + 500) / 1000).unwrap_or(u32::MAX),
    })
}

impl Store {
    pub fn stats(&self, typing_wpm: u32) -> Result<Stats> {
        self.stats_on(Local::now().date_naive(), typing_wpm)
    }

    pub(super) fn stats_on(&self, today: NaiveDate, typing_wpm: u32) -> Result<Stats> {
        let days = self.days("0000-01-01", "9999-12-31")?;
        let since = today.checked_sub_days(Days::new(PACE_DAYS - 1)).unwrap_or(today);
        let recent: Vec<Spoken> = self
            .lock()
            .prepare_cached("SELECT pace_words, pace_ms FROM days WHERE date >= ?1 AND pace_ms > 0")?
            .query_map([since.to_string()], |r| Ok(Spoken { words: r.get(0)?, duration_ms: r.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(stats::stats(&days, &recent, &today.to_string(), typing_wpm))
    }

    /// Local dates, inclusive, oldest first, only days with words.
    pub fn days(&self, from: &str, to: &str) -> Result<Vec<DayTotal>> {
        let conn = self.lock();
        let mut select = conn.prepare_cached(
            "SELECT date, words, dictations, duration_ms FROM days
             WHERE date BETWEEN ?1 AND ?2 AND words > 0 ORDER BY date",
        )?;
        let days = select.query_map([from, to], day)?.collect::<rusqlite::Result<_>>()?;
        Ok(days)
    }
}
