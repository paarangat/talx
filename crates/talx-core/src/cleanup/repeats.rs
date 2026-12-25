//! Doubled words and words that were cut off. Doubling is often meant ("very very", "bye bye",
//! Hindi "धीरे धीरे"), so in most languages only small words count as a stumble.

use super::line::{Edge, Is, Line};
use crate::language::{base, is_common};
use crate::ChangeReason;

/// English words people double on purpose.
const MEANT: &[&str] = &[
    "that", "had", "no", "yes", "yeah", "very", "really", "so", "much", "more", "many", "far", "long", "way",
    "too", "bye", "ha", "haha", "knock", "now", "there", "blah", "la", "again", "please", "ok", "okay",
    "hey", "go", "well", "night", "big", "old", "new", "good", "never", "always", "wait", "stop", "come",
    "hear", "thank", "thanks", "love", "like", "is", "do", "you", "her", "tut", "ding", "beep", "tick",
    "chop", "half", "fifty", "less", "up", "down", "round", "over", "out", "deep", "super", "real", "right",
    "sure", "win", "pretty", "boom", "wow", "oh", "ah", "mm", "sorry", "just",
];

/// Small words nobody doubles on purpose.
const STUMBLES: &[(&str, &[&str])] = &[
    (
        "de",
        &[
            "ich", "wir", "und", "ein", "eine", "mit", "auf", "für", "ist", "nicht", "im", "in", "von",
            "aber", "er", "zu", "dass",
        ],
    ),
    (
        "es",
        &[
            "el", "la", "los", "las", "de", "que", "y", "en", "un", "una", "por", "con", "para", "es", "yo",
            "pero",
        ],
    ),
    (
        "fr",
        &[
            "le", "la", "les", "de", "des", "et", "un", "une", "je", "est", "pour", "dans", "à", "que",
            "sur", "mais",
        ],
    ),
    ("it", &["il", "la", "di", "che", "e", "un", "una", "per", "con", "è", "io", "ma", "le", "in"]),
    ("pt", &["o", "a", "os", "de", "que", "e", "um", "uma", "com", "para", "é", "eu", "mas", "em"]),
    ("nl", &["de", "het", "een", "en", "ik", "van", "met", "voor", "we", "maar", "in", "op", "is"]),
    (
        "hi",
        &[
            "main",
            "mein",
            "aur",
            "ko",
            "ka",
            "ki",
            "ke",
            "se",
            "hai",
            "मैं",
            "और",
            "को",
            "का",
            "की",
            "के",
            "से",
            "है",
            "में",
        ],
    ),
];

/// "I want I want to": a doubled phrase counts when it starts the way a sentence or a question does.
const STARTS: &[&str] = &[
    "i", "we", "he", "she", "it", "they", "can", "could", "would", "will", "are", "the", "a", "an", "to",
    "in", "this", "let's", "what", "how", "if", "when", "where", "my", "your", "our", "i'm", "i'll", "it's",
    "we're", "there's", "for", "with", "at", "on",
];
const LONGEST_PHRASE: usize = 4;

pub fn take_out(line: &mut Line, language: Option<&str>) {
    cut_off(line);
    let Some(language) = language.map(base) else { return };
    let english = language == "en";
    let small = STUMBLES.iter().find(|(l, _)| *l == language).map(|(_, words)| *words);
    if !english && small.is_none() {
        return;
    }
    let is_stumble = |line: &Line, first: usize, second: usize| {
        let word = line.word(first);
        match small {
            Some(small) => small.contains(&word.as_str()),
            // Two names in a row are one name ("New York New York"), as are single letters.
            None if line.left(second) == Edge::Pause => STARTS.contains(&word.as_str()),
            None => {
                let long_enough = word.chars().count() > 1 || matches!(word.as_str(), "i" | "a");
                let name = line.at(second).starts_with(char::is_uppercase)
                    && !matches!(word.as_str(), "i")
                    && !line.opens(first);
                long_enough
                    && !name
                    && word.chars().all(|c| c.is_alphabetic() || c == '\'')
                    && !MEANT.contains(&word.as_str())
            }
        }
    };

    let mut words = line.words();
    let mut at = 0;
    while at + 1 < words.len() {
        let doubled = follows(line, words[at], words[at + 1])
            && line.word(words[at]) == line.word(words[at + 1])
            && is_stumble(line, words[at], words[at + 1]);
        let length = if doubled {
            1
        } else if english {
            phrase(line, &words[at..])
        } else {
            0
        };
        if length == 0 {
            at += 1;
            continue;
        }
        drop_copy(line, words[at + length], words[at + 2 * length - 1]);
        words.drain(at + length..at + 2 * length);
    }
}

/// Only a blank, or one comma, between the two.
fn follows(line: &Line, first: usize, second: usize) -> bool {
    let between: Vec<Is> = (first + 1..second).filter_map(|k| line.is(k)).collect();
    matches!(between.as_slice(), [Is::Space] | [Is::Pause, Is::Space])
}

/// How many words are said twice from here on, or 0.
fn phrase(line: &Line, words: &[usize]) -> usize {
    if !STARTS.contains(&line.word(words[0]).as_str()) {
        return 0;
    }
    (2..=LONGEST_PHRASE)
        .rev()
        // "I know, I know." is meant; a stumble goes on.
        .find(|&n| {
            words.len() > 2 * n
                && (0..2 * n).all(|k| follows(line, words[k], words[k + 1]))
                && (0..n).all(|k| line.word(words[k]) == line.word(words[k + n]))
        })
        .unwrap_or(0)
}

/// The second copy goes, with the blank or comma before it; the first keeps its capital.
fn drop_copy(line: &mut Line, from: usize, to: usize) {
    let edit = line.begin(ChangeReason::Repeat);
    line.erase_left(from, &[Is::Space, Is::Pause], edit);
    for i in from..=to {
        line.erase(i, edit);
    }
}

/// "I wa- I want" keeps its false start, "wa- want" and "b-b-but" do not.
fn cut_off(line: &mut Line) {
    for i in line.words() {
        let Some(dash) = line.next(i).filter(|&d| matches!(line.at(d), "-" | "–" | "—")) else {
            continue;
        };
        let Some(after) = line.next(dash) else { continue };
        let fragment = line.word(i);
        let spaced = line.is(after) == Some(Is::Space);
        let Some(next) = (if spaced { line.next(after) } else { Some(after) }).filter(|&n| line.is_word(n))
        else {
            continue;
        };
        let whole = line.word(next);
        // "b-b-but": only a sound said twice is a stutter; "re-read" and "x-ray" are words.
        let again = next_word_after_dash(line, next).is_some_and(|n| line.word(n).starts_with(&fragment));
        let stutter = fragment.chars().count() <= 2
            && fragment.chars().all(char::is_alphabetic)
            && whole == fragment
            && again;
        let last_of_stutter = i > 0
            && fragment.chars().count() <= 2
            && whole.len() > fragment.len()
            && whole.starts_with(&fragment)
            && (0..i).rev().take(3).any(|k| line.reason(k) == Some(ChangeReason::Repeat));
        let fragment_of =
            spaced && whole.starts_with(&fragment) && whole.len() > fragment.len() && !is_common(&fragment);
        if stutter || last_of_stutter || fragment_of {
            let edit = line.begin(ChangeReason::Repeat);
            let capital = line.at(i).starts_with(char::is_uppercase);
            for k in i..next {
                line.erase(k, edit);
            }
            if capital {
                line.raise(next, edit);
            }
        }
    }
}

fn next_word_after_dash(line: &Line, i: usize) -> Option<usize> {
    let dash = line.next(i).filter(|&d| line.at(d) == "-")?;
    line.next(dash).filter(|&n| line.is_word(n))
}
