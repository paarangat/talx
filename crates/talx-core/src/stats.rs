//! The few numbers Talx shows, and the arithmetic behind them.

use crate::{DayTotal, Stats};
use chrono::{Days, NaiveDate};
use std::collections::BTreeSet;

/// Finished dictations, one or a day of them, as far as the statistics care.
#[derive(Clone, Copy, Debug)]
pub struct Spoken {
    pub words: u32,
    pub duration_ms: u32,
}

/// A pace from less than a minute of speech says nothing.
const ENOUGH_SPEECH_MS: u64 = 60_000;

/// Word counts of the English texts, rounded down. All are old enough to be in the public
/// domain, so anyone can count them again.
const MILESTONES: &[(u64, &str)] = &[
    (270, "the Gettysburg Address"),
    (2_100, "The Tell-Tale Heart"),
    (4_400, "the United States Constitution"),
    (26_000, "Alice in Wonderland"),
    (38_000, "Heart of Darkness"),
    (47_000, "The Great Gatsby"),
    (66_000, "Treasure Island"),
    (74_000, "Frankenstein"),
    (120_000, "Pride and Prejudice"),
    (160_000, "Dracula"),
    (208_000, "Moby-Dick"),
    (560_000, "War and Peace"),
    (880_000, "everything Shakespeare wrote"),
];

/// Very short dictations and recordings left running say nothing about how fast somebody talks.
pub fn counts_for_pace(words: u32, duration_ms: u32) -> bool {
    let per_minute = u64::from(words) * 60_000 / u64::from(duration_ms.max(1));
    words >= 3 && (30..=400).contains(&per_minute)
}

/// `days` is ordered oldest first and has no entry for silent days. `today` is a local date.
/// `recent` holds the last 30 days, for the speaking pace.
pub fn stats(days: &[DayTotal], recent: &[Spoken], today: &str, typing_wpm: u32) -> Stats {
    let typing = f64::from(typing_wpm.max(1));
    let saved = |d: &DayTotal| (f64::from(d.words) / typing - f64::from(d.seconds) / 60.0).max(0.0);
    let now = days.iter().find(|d| d.date == today).cloned().unwrap_or(DayTotal {
        date: today.to_string(),
        words: 0,
        dictations: 0,
        seconds: 0,
    });
    let total_words = days.iter().map(|d| u64::from(d.words)).sum();
    let (streak, best_streak, best_since) = streaks(days, today);
    Stats {
        pace: pace(recent),
        minutes_saved_today: saved(&now) as u32,
        today: now,
        total_words,
        total_minutes_saved: days.iter().map(saved).sum::<f64>() as u64,
        streak,
        best_streak,
        best_streak_since: best_since.map(|d| d.to_string()),
        milestone: milestone(total_words),
    }
}

fn pace(recent: &[Spoken]) -> Option<u32> {
    let (words, ms) = recent
        .iter()
        .filter(|s| counts_for_pace(s.words, s.duration_ms))
        .fold((0u64, 0u64), |(w, ms), s| (w + u64::from(s.words), ms + u64::from(s.duration_ms)));
    (ms >= ENOUGH_SPEECH_MS).then(|| ((words * 60_000 + ms / 2) / ms) as u32)
}

/// The current streak, the longest one, and the day the longest began.
fn streaks(days: &[DayTotal], today: &str) -> (u32, u32, Option<NaiveDate>) {
    let spoken: BTreeSet<NaiveDate> =
        days.iter().filter(|d| d.words > 0).filter_map(|d| d.date.parse().ok()).collect();
    let (mut run, mut best) = (0u32, (0u32, None));
    let mut last: Option<NaiveDate> = None;
    for day in &spoken {
        run = if last.and_then(|d| d.succ_opt()) == Some(*day) { run + 1 } else { 1 };
        if run > best.0 {
            best = (run, day.checked_sub_days(Days::new(u64::from(run) - 1)));
        }
        last = Some(*day);
    }
    // A morning without a word yet has not broken anything.
    let alive = match (last, today.parse::<NaiveDate>()) {
        (Some(last), Ok(today)) => (today - last).num_days() <= 1,
        _ => false,
    };
    (if alive { run } else { 0 }, best.0, best.1)
}

fn milestone(total: u64) -> Option<String> {
    let (words, name) = MILESTONES.iter().rev().find(|(words, _)| *words <= total)?;
    // "About" stretches to a sixth more; beyond that it would be a fib.
    Some(if total * 6 <= words * 7 {
        format!("about as long as {name}")
    } else {
        format!("longer than {name}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(date: &str, words: u32, seconds: u32) -> DayTotal {
        DayTotal { date: date.into(), words, dictations: 1, seconds }
    }
    fn spoken(words: u32, secs: u32) -> Spoken {
        Spoken { words, duration_ms: secs * 1000 }
    }

    #[test]
    fn streaks_survive_the_morning_and_the_turn_of_the_year() {
        let days = [
            day("2026-11-01", 10, 1),
            day("2026-11-02", 10, 1),
            day("2026-11-03", 10, 1),
            day("2026-11-04", 10, 1),
            day("2026-12-31", 10, 1),
            day("2027-01-01", 10, 1),
        ];
        for (today, streak) in [("2027-01-01", 2), ("2027-01-02", 2), ("2027-01-03", 0)] {
            let s = stats(&days, &[], today, 40);
            assert_eq!((s.streak, s.best_streak), (streak, 4), "{today}");
            assert_eq!(s.best_streak_since.as_deref(), Some("2026-11-01"));
        }
        assert_eq!(stats(&[], &[], "2027-01-01", 40).streak, 0);
    }

    #[test]
    fn time_saved_is_never_negative_and_adds_up_by_day() {
        // 400 words take 10 minutes to type and took 3 to say; the slow day takes nothing away.
        let days = [day("2026-12-01", 20, 600), day("2026-12-02", 400, 180)];
        let s = stats(&days, &[], "2026-12-02", 40);
        assert_eq!((s.minutes_saved_today, s.total_minutes_saved, s.total_words), (7, 7, 420));
        assert_eq!(stats(&days, &[], "2026-12-01", 40).minutes_saved_today, 0);
    }

    #[test]
    fn pace_needs_enough_real_speech() {
        assert_eq!(stats(&[], &[spoken(50, 20)], "2026-12-02", 40).pace, None);
        assert_eq!(
            stats(&[], &[spoken(150, 60), spoken(1, 600), spoken(5, 900)], "2026-12-02", 40).pace,
            Some(150)
        );
    }

    #[test]
    fn milestones_do_not_exaggerate() {
        assert_eq!(milestone(100), None);
        assert_eq!(milestone(26_500).as_deref(), Some("about as long as Alice in Wonderland"));
        assert_eq!(milestone(36_000).as_deref(), Some("longer than Alice in Wonderland"));
        assert!(MILESTONES.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
