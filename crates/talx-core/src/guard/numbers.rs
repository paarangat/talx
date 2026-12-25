//! Numbers survive tidying: "twenty five" may become 25, never 20.

use crate::language::guess;
use crate::text::fold;
use std::collections::HashSet;

const UNITS: &[&str] = &[
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: &[&str] = &["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
const SCALES: &[(&str, u64)] = &[
    ("hundred", 100),
    ("thousand", 1_000),
    ("million", 1_000_000),
    ("billion", 1_000_000_000),
    ("lakh", 100_000),
    ("crore", 10_000_000),
];
const ORDINALS: &[(&str, u64)] = &[
    ("first", 1),
    ("second", 2),
    ("third", 3),
    ("fourth", 4),
    ("fifth", 5),
    ("sixth", 6),
    ("seventh", 7),
    ("eighth", 8),
    ("ninth", 9),
    ("tenth", 10),
    ("eleventh", 11),
    ("twelfth", 12),
    ("thirteenth", 13),
    ("fourteenth", 14),
    ("fifteenth", 15),
    ("sixteenth", 16),
    ("seventeenth", 17),
    ("eighteenth", 18),
    ("nineteenth", 19),
    ("twentieth", 20),
    ("thirtieth", 30),
];
/// Words that stand for a number without being one.
const ALSO: &[(&str, &[u64])] = &[
    ("noon", &[12]),
    ("midday", &[12]),
    ("midnight", &[0, 12, 24]),
    ("dozen", &[12]),
    ("couple", &[2]),
    ("pair", &[2]),
    ("once", &[1]),
    ("twice", &[2]),
    ("half", &[30, 5, 50, 2]),
    ("quarter", &[15, 45, 25, 4]),
    ("both", &[2]),
    ("double", &[2]),
    ("oh", &[0]),
];

#[derive(Clone, Copy)]
enum Part {
    Unit(u64),
    Ten(u64),
    Scale(u64),
    And,
}

fn part(word: &str) -> Option<Part> {
    let at = |list: &[&str]| list.iter().position(|w| *w == word).map(|n| n as u64);
    let ordinal = |word: &str| ORDINALS.iter().find(|(w, _)| *w == word).map(|(_, n)| *n);
    at(UNITS)
        .or_else(|| ordinal(word).filter(|n| *n < 20))
        .map(Part::Unit)
        .or_else(|| at(TENS).map(|n| (n + 2) * 10).or_else(|| ordinal(word)).map(Part::Ten))
        .or_else(|| {
            SCALES
                .iter()
                .find(|(w, _)| *w == word || word.strip_suffix('s') == Some(w))
                .map(|(_, n)| Part::Scale(*n))
        })
        .or_else(|| (word == "and").then_some(Part::And))
}

pub fn is_number(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit())
        || !matches!(part(word), None | Some(Part::And))
        || ALSO.iter().any(|(w, _)| *w == word)
}

/// "two hundred and five" → 205. `None` when the words do not make one number.
fn value(parts: &[Part]) -> Option<u64> {
    let (mut total, mut current, mut room) = (0u64, 0u64, u64::MAX);
    for part in parts {
        match *part {
            // A unit fits behind a ten, a ten behind a hundred.
            Part::Unit(n) if room >= 10 && (n < 10 || room >= 100) => (current, room) = (current + n, 1),
            Part::Ten(n) if room >= 100 => (current, room) = (current + n, 10),
            Part::Scale(100) if current < 100 => (current, room) = (current.max(1) * 100, 100),
            Part::Scale(n) if n > 100 => {
                total += current.max(1).checked_mul(n)?;
                (current, room) = (0, u64::MAX);
            }
            Part::And if current + total > 0 => {}
            _ => return None,
        }
    }
    Some(total + current)
}

/// Every number the words can stand for.
struct Said {
    values: HashSet<u64>,
    /// "one two three" → "123", also for years ("twenty twenty six").
    joined: Vec<String>,
    /// The longest numbers, one after the other.
    whole: Vec<u64>,
}

fn said(words: &[String]) -> Said {
    let mut said = Said { values: HashSet::new(), joined: Vec::new(), whole: Vec::new() };
    let mut i = 0;
    let mut whole_until = 0;
    while i < words.len() {
        let parts: Vec<Part> = words[i..].iter().map_while(|w| part(w)).take(12).collect();
        if parts.is_empty() || matches!(parts[0], Part::And) {
            i += 1;
            continue;
        }
        let mut longest = None;
        for end in 1..=parts.len() {
            if matches!(parts[end - 1], Part::And) {
                continue;
            }
            if let Some(n) = value(&parts[..end]) {
                said.values.insert(n);
                longest = Some((end, n));
            }
        }
        let mut digits = String::new();
        for part in &parts {
            match part {
                Part::Unit(n) | Part::Ten(n) => digits.push_str(&n.to_string()),
                _ => break,
            }
        }
        said.joined.push(digits);
        // "twenty twenty six"
        for split in 1..parts.len() {
            if let (Some(a @ 10..=99), Some(b @ 0..=99)) =
                (value(&parts[..split]), value(&parts[split..(split + 2).min(parts.len())]))
            {
                said.values.insert(a * 100 + b);
            }
            if let (Some(a @ 10..=99), Some(b @ 0..=99)) =
                (value(&parts[..split]), value(&parts[split..split + 1]))
            {
                said.values.insert(a * 100 + b);
            }
        }
        if let Some((end, n)) = longest.filter(|_| i >= whole_until) {
            // "One" and "second" are mostly not numbers.
            let counts = end > 1
                || matches!(parts[0], Part::Unit(2..) | Part::Ten(_))
                    && !ORDINALS.iter().any(|(w, _)| *w == words[i]);
            if counts {
                said.whole.push(n);
            }
            whole_until = i + end;
        }
        i += 1;
    }
    for word in words {
        if let Some((_, numbers)) = ALSO.iter().find(|(w, _)| w == word) {
            said.values.extend(*numbers);
        }
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let plain: Vec<u64> = said.values.iter().copied().filter(|n| *n < 60).collect();
    if has(&["to", "till", "before"]) {
        // "ten to four" → 3:50
        said.values.extend(plain.iter().flat_map(|n| [n.saturating_sub(1), 60 - n]));
    }
    if has(&["pm", "p.m", "afternoon", "evening", "tonight", "night"]) {
        said.values.extend(plain.iter().map(|n| n + 12));
    }
    if has(&["half"]) {
        // "two and a half million", "half a million"
        for (_, scale) in SCALES.iter().filter(|(w, _)| has(&[w])) {
            said.values.insert(scale / 2);
            said.values.extend(plain.iter().map(|n| n * scale + scale / 2));
        }
    }
    said
}

/// Runs of digits with the signs inside them: "2,500", "3:30", "+49 30".
fn figures(text: &str) -> Vec<String> {
    let text = fold(text);
    let mut figures = Vec::new();
    for line in text.lines() {
        let line = line.trim_start();
        // "1." at the start of a line numbers a list.
        let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let is_item = (1..=2).contains(&digits)
            && line[digits..].starts_with(['.', ')'])
            && line[digits + 1..].starts_with(' ');
        let line = if is_item { &line[digits..] } else { line };
        let found = line.split(|c: char| !(c.is_ascii_digit() || ".,:/-".contains(c)));
        figures.extend(
            found
                .map(|f| f.trim_matches(|c: char| !c.is_ascii_digit()))
                .filter(|f| !f.is_empty())
                .map(String::from),
        );
    }
    figures
}

fn digits(figure: &str) -> String {
    figure.chars().filter(char::is_ascii_digit).collect()
}

/// 0 for "00", so 05 and 5 are the same.
fn parts(figure: &str) -> impl Iterator<Item = u64> + '_ {
    figure.split(|c: char| !c.is_ascii_digit()).filter_map(|p| p.parse().ok())
}

/// `words` are the words heard. Says what the model did wrong.
pub fn check(words: &[String], heard: &str, answer: &str, changed_mind: bool) -> Result<(), &'static str> {
    const DROPPED: &str = "dropped a number";
    const CHANGED: &str = "changed a number";
    let (old, new) = (figures(heard), figures(answer));
    let (old_words, new_words) = (said(words), said(&crate::text::words(answer)));
    let all_old: String = old.iter().map(|f| digits(f)).collect();
    let all_new: String = new.iter().map(|f| digits(f)).collect();
    let knows_numbers = matches!(guess(words), Some("en")) || !old_words.values.is_empty() || !old.is_empty();

    let in_figures = |list: &[String], all: &str, figure: &str| {
        let wanted = digits(figure);
        list.iter().any(|f| digits(f) == wanted) || wanted.len() >= 3 && all.contains(&wanted)
    };
    for figure in &new {
        let whole = digits(figure);
        let from_words =
            |n: u64| old_words.values.contains(&n) || old.iter().any(|f| parts(f).any(|p| p == n));
        let known = in_figures(&old, &all_old, figure)
            || whole.parse().is_ok_and(from_words)
            || whole.len() >= 2 && old_words.joined.iter().any(|j| j.contains(&whole))
            || parts(figure).all(|n| from_words(n) || n == 0);
        if !known && knows_numbers {
            return Err(CHANGED);
        }
    }
    if changed_mind {
        return Ok(());
    }
    let written = |n: u64| {
        let same = |m: u64| m == n || m + 1 == n || m == n + 12 || n < 60 && m == 60 - n;
        new_words.values.contains(&n)
            || new.iter().any(|f| {
                digits(f).parse() == Ok(n) || parts(f).any(|m| if f.contains(':') { same(m) } else { m == n })
            })
            || n > 9 && all_new.contains(&n.to_string())
    };
    let figure_is_kept = |f: &String| {
        in_figures(&new, &all_new, f) || digits(f).parse().is_ok_and(written) || parts(f).all(written)
    };
    let word_is_kept = |n: &u64| {
        // "one two three" → 123, "twenty twenty six" → 2026, "two and a half" → 2.5
        written(*n) || all_new.contains(&n.to_string()) || new_words.whole.contains(n)
    };
    if !old.iter().all(figure_is_kept) || !old_words.whole.iter().all(word_is_kept) {
        return Err(if new.len() + new_words.whole.len() < old.len() + old_words.whole.len() {
            DROPPED
        } else {
            CHANGED
        });
    }
    Ok(())
}
