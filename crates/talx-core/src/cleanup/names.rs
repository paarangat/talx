//! The personal dictionary at work.
//!
//! What you taught Talx is always replaced. A word that only sounds like an entry is replaced
//! when it is not an everyday word, and only in English, whose spelling the sound rules know.

use super::line::{Is, Line};
use super::Cleaned;
use crate::language::is_common;
use crate::text::{fold, pieces, Kind};
use crate::{ChangeReason, Word};
use std::collections::HashMap;

/// Shorter names sound like too many other things.
const SHORTEST_BY_SOUND: usize = 4;
/// "cooper netties" → Kubernetes. More words than this are a sentence.
const MOST_PARTS: usize = 3;

struct Entry<'a> {
    word: &'a Word,
    /// Pieces to look for, blanks and hyphens left out.
    look_for: Vec<String>,
}

pub fn apply(line: &mut Line, words: &[Word], by_sound: bool, out: &mut Cleaned) {
    if words.is_empty() {
        return;
    }
    let mut by_first: HashMap<String, Vec<Entry>> = HashMap::new();
    for word in words {
        for variant in word.heard.iter().chain([&word.word]) {
            let look_for: Vec<String> = pieces(variant)
                .filter(|(p, k)| *k != Kind::Space && *p != "-")
                .map(|(p, _)| fold(p))
                .collect();
            if let Some(first) = look_for.first() {
                by_first.entry(first.clone()).or_default().push(Entry { word, look_for });
            }
        }
    }
    // The longest wins: "New York Times" before "New York".
    by_first.values_mut().for_each(|entries| entries.sort_by_key(|e| std::cmp::Reverse(e.look_for.len())));

    let sounds = if by_sound { sounds_of(words) } else { HashMap::new() };
    let mut done = 0;
    for i in 0..line.len() {
        if i < done || line.at(i).is_empty() || line.is(i) == Some(Is::Space) || in_address(line, i) {
            continue;
        }
        let own = without_ending(&line.word(i)).0;
        let found = [line.word(i), own].iter().find_map(|first| {
            by_first.get(first)?.iter().find_map(|e| Some((e.word, matches(line, i, &e.look_for)?)))
        });
        if let Some((word, last)) = found {
            replace(line, i, last, word, out);
            done = last + 1;
        } else if let Some((word, last)) = sounds_like(line, i, &sounds) {
            replace(line, i, last, word, out);
            done = last + 1;
        }
    }
}

/// "pria's" → ("pria", "'s")
fn without_ending(word: &str) -> (String, &'static str) {
    match word.strip_suffix("'s") {
        Some(stem) => (stem.to_string(), "'s"),
        None => (word.to_string(), ""),
    }
}

/// The last piece when `look_for` stands at `i`. A blank matches a hyphen and the other way round.
fn matches(line: &Line, i: usize, look_for: &[String]) -> Option<usize> {
    let mut at = i;
    for (n, wanted) in look_for.iter().enumerate() {
        if n > 0 {
            at = line.next(at)?;
            if line.is(at) == Some(Is::Space) || line.at(at) == "-" {
                at = line.next(at)?;
            }
        }
        let here = line.word(at);
        let last = n + 1 == look_for.len();
        if here != *wanted && !(last && without_ending(&here).0 == *wanted) {
            return None;
        }
    }
    Some(at)
}

/// Part of a mail address, a path or a file name.
fn in_address(line: &Line, i: usize) -> bool {
    let joins = |k: Option<usize>| k.is_some_and(|k| matches!(line.at(k), "@" | "/" | "\\" | "_" | "#"));
    joins(line.prev(i)) || joins(line.next(i))
}

fn replace(line: &mut Line, from: usize, to: usize, word: &Word, out: &mut Cleaned) {
    out.used_words.push(word.id.clone());
    let now: String = (from..=to).map(|i| line.at(i)).collect();
    let ending = &now[now.len() - without_ending(&fold(&now)).1.len()..];
    let written = format!("{}{ending}", word.word);
    // A capital at the start of a sentence is no mistake.
    if now == written
        || (line.opens(from) && word.word.chars().all(|c| !c.is_uppercase()) && fold(&now) == fold(&written))
    {
        return;
    }
    let edit = line.begin(ChangeReason::Dictionary);
    for i in from..=to {
        line.erase(i, edit);
    }
    line.write(from, written, edit);
}

/// Entries by the first sound, with their whole sound.
type Sounds<'a> = HashMap<char, Vec<(String, &'a Word)>>;

fn sounds_of(words: &[Word]) -> Sounds<'_> {
    let mut sounds = Sounds::new();
    for word in words.iter().filter(|w| !w.word.chars().any(|c| c.is_ascii_digit())) {
        let letters: String = word.word.chars().filter(|c| c.is_alphabetic()).collect();
        let sound = sound_of(&letters);
        if letters.chars().count() >= SHORTEST_BY_SOUND && sound.chars().count() >= 3 {
            sounds.entry(sound.chars().next().unwrap_or(' ')).or_default().push((sound, word));
        }
    }
    sounds
}

fn sounds_like<'a>(line: &Line, i: usize, sounds: &Sounds<'a>) -> Option<(&'a Word, usize)> {
    if sounds.is_empty() || !line.is_word(i) {
        return None;
    }
    let mut last = i;
    let mut joined = String::new();
    let mut everyday = true;
    for part in 0..MOST_PARTS {
        if part > 0 {
            let gap = line.next(last).filter(|&g| line.is(g) == Some(Is::Space))?;
            last = line.next(gap).filter(|&n| line.is_word(n) && !in_address(line, n))?;
        }
        let word = without_ending(&line.word(last)).0;
        if !word.chars().all(char::is_alphabetic) {
            return None;
        }
        everyday = everyday && is_common(&word);
        joined.push_str(&word);
        if !everyday && joined.chars().count() >= SHORTEST_BY_SOUND {
            let heard = sound_of(&joined);
            let known = heard.chars().next().and_then(|first| sounds.get(&first));
            if let Some((_, word)) =
                known.and_then(|known| known.iter().find(|(wanted, _)| is_close(&heard, wanted)))
            {
                return Some((word, last));
            }
        }
    }
    None
}

/// The longer the word, the more of it may be off.
fn is_close(heard: &str, wanted: &str) -> bool {
    let allowed = match wanted.chars().count() {
        0..=6 => 0,
        7..=9 => 1,
        _ => 2,
    };
    distance(heard, wanted, allowed) <= allowed
}

/// A rough English pronunciation: "Priya" and "pria", "Vercel" and "versel" come out the same.
pub(crate) fn sound_of(word: &str) -> String {
    let mut s: String = word
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 's',
            c => c,
        })
        .collect();
    for (letters, sound) in [
        ("sch", "S"),
        ("tch", "C"),
        ("sh", "S"),
        ("ch", "C"),
        ("th", "T"),
        ("ph", "f"),
        ("ck", "k"),
        ("gh", "g"),
        ("wh", "w"),
        ("qu", "kw"),
        ("x", "ks"),
        ("ce", "se"),
        ("ci", "si"),
        ("cy", "si"),
        ("c", "k"),
        ("q", "k"),
        ("z", "s"),
        ("ee", "i"),
        ("ea", "i"),
        ("ie", "i"),
        ("ey", "i"),
        ("y", "i"),
        ("oo", "u"),
        ("ou", "u"),
        ("w", "v"),
    ] {
        if s.contains(letters) {
            s = s.replace(letters, sound);
        }
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    if out.chars().count() > 3 && out.ends_with('e') {
        out.pop();
    }
    out
}

/// Edit distance; anything above `limit` is only known to be above it.
pub(crate) fn distance(a: &str, b: &str, limit: usize) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > limit {
        return limit + 1;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = diagonal + usize::from(x != y);
            diagonal = row[j + 1];
            row[j + 1] = change.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_sound_alike_are_close_and_others_are_not() {
        for (heard, word) in [
            ("pria", "Priya"),
            ("preeya", "Priya"),
            ("eelya", "Ilya"),
            ("versel", "Vercel"),
            ("coobernetes", "Kubernetes"),
            ("cooperneties", "Kubernetes"),
            ("philip", "Filip"),
            ("shawna", "Schawna"),
            ("zoe", "Zoé"),
        ] {
            assert!(
                is_close(&sound_of(heard), &sound_of(word)),
                "{heard} {word}: {} {}",
                sound_of(heard),
                sound_of(word)
            );
        }
        for (heard, word) in [
            ("marvel", "Marcel"),
            ("sigma", "Figma"),
            ("dieser", "Dieter"),
            ("kia", "Kai"),
            ("superman", "Supabase"),
            ("tokio", "Pinokio"),
        ] {
            assert!(!is_close(&sound_of(heard), &sound_of(word)), "{heard} {word}");
        }
    }
}
