//! Decides whether a writing model's answer can be trusted to say what you said.
//!
//! The rules' own text is always there to fall back on, so when in doubt the answer goes.

mod numbers;
#[cfg(test)]
mod tests;

use crate::cleanup::{distance, sound_of};
use crate::language::{guess, is_common, is_small, script, Script};
use crate::marks::SECOND_THOUGHTS;
use crate::text::{count_words, fold, pieces, starts_upper, words, Kind};
use crate::Strength;
use std::collections::HashMap;

/// How far an answer may move away from the words heard.
struct Room {
    shortest: f32,
    longest: f32,
    /// Share of the answer's meaningful words that were never said.
    new: f32,
    /// Share of the meaningful words heard that must still be there.
    kept: f32,
}

const TIDY: Room = Room { shortest: 0.5, longest: 1.3, new: 0.35, kept: 0.5 };
const REPHRASE: Room = Room { shortest: 0.25, longest: 1.4, new: 0.6, kept: 0.3 };
/// Words of slack, so short texts are not judged by percentages.
const SLACK: f32 = 3.0;

/// How a model begins when it talks to you instead of tidying.
const CHATTER: &[&str] = &[
    "sure",
    "certainly",
    "of course",
    "absolutely",
    "here is",
    "here's",
    "here are",
    "i'm sorry",
    "i am sorry",
    "i apologize",
    "i can't",
    "i'm unable",
    "i am unable",
    "i'd be happy",
    "i would be happy",
    "i'm happy to",
    "happy to help",
    "as an ai",
    "as a language model",
    "great question",
    "thank you for",
    "the cleaned",
    "cleaned text",
    "corrected text",
    "gern",
    "natürlich, hier",
    "claro",
    "por supuesto",
    "bien sûr",
];

/// These stay in a question that was only written down.
const ASKING: &[&str] = &[
    "what",
    "what's",
    "when",
    "where",
    "where's",
    "who",
    "who's",
    "whose",
    "why",
    "how",
    "how's",
    "which",
    "was",
    "wann",
    "wo",
    "wer",
    "warum",
    "wie",
    "qué",
    "cuándo",
    "dónde",
    "quién",
    "cómo",
    "quoi",
    "quand",
    "où",
    "qui",
    "pourquoi",
    "comment",
    "cosa",
    "quando",
    "dove",
    "chi",
    "perché",
    "come",
    "onde",
    "quem",
    "como",
    "kya",
    "kab",
    "kahan",
    "kaun",
    "kyun",
    "kaise",
    "क्या",
    "कब",
    "कहाँ",
    "कौन",
    "क्यों",
    "कैसे",
];
/// Questions without a question word begin with one of these.
const ASKING_FIRST: &[&str] =
    &["is", "are", "do", "does", "did", "can", "could", "would", "will", "should", "have", "has"];
const YES_OR_NO: &[&str] =
    &["yes", "no", "ja", "nein", "sí", "oui", "non", "sì", "sim", "não", "हाँ", "नहीं", "haan"];

const NOT: &[&str] = &[
    "not",
    "never",
    "cannot",
    "without",
    "nothing",
    "nobody",
    "none",
    "neither",
    "nicht",
    "kein",
    "keine",
    "keinen",
    "nie",
    "niemals",
    "ohne",
    "nichts",
    "nunca",
    "nada",
    "sin",
    "jamás",
    "pas",
    "jamais",
    "rien",
    "sans",
    "non",
    "mai",
    "senza",
    "niente",
    "não",
    "sem",
    "niet",
    "geen",
    "nooit",
    "zonder",
    "nahi",
    "nahin",
    "mat",
    "नहीं",
    "मत",
    "не",
    "нет",
    "никогда",
    "без",
];

/// `Err` carries one plain sentence for the interface, such as
/// "The writing model dropped a number, so Talx kept your words."
pub fn check(heard: &str, answer: &str, strength: Strength) -> Result<(), String> {
    let kept = |did: &str| Err(format!("The writing model {did}, so Talx kept your words."));
    if answer.trim().is_empty() {
        return kept("gave no answer");
    }
    let (old, new) = (words(heard), words(answer));
    if old == new {
        return Ok(());
    }
    let room = if strength == Strength::Strong { &REPHRASE } else { &TIDY };
    // "At five, no, at six": now things may go missing on purpose.
    let changed_mind = old.iter().any(|w| SECOND_THOUGHTS.contains(&w.as_str()));

    if is_chatter(&old, answer) {
        return kept("talked to you instead of tidying your words");
    }
    if changes_script(heard, answer) {
        return kept("switched to another alphabet");
    }
    if old.len() >= 6 && new.len() >= 6 {
        if let (Some(a), Some(b)) = (guess(&old), guess(&new)) {
            if a != b {
                return kept("translated your words");
            }
        }
    }

    let meant =
        |words: &[String]| -> Vec<String> { words.iter().filter(|w| has_meaning(w)).cloned().collect() };
    let (old_meant, new_meant) = (meant(&old), meant(&new));
    let missing_from = |list: &[String], w: &String| !list.iter().any(|o| is_same_word(o, w));
    let added = new_meant.iter().filter(|w| missing_from(&old, w)).count();
    let lost = old_meant.iter().filter(|w| missing_from(&new, w)).count();

    if !changed_mind && is_answered(heard, &old, answer, &new, added) {
        return kept("answered your question instead of writing it down");
    }
    numbers::check(&old, heard, answer, changed_mind).or_else(kept)?;
    if !changed_mind && addresses(heard).any(|a| !fold(answer).contains(&a)) {
        return kept("changed an address");
    }
    if !changed_mind && names(heard).iter().any(|n| !new.iter().any(|w| is_same_name(n, w))) {
        return kept("changed a name");
    }
    if let Some(did) = turns_around(&old, &new, changed_mind) {
        return kept(did);
    }

    let (before, after) = (count_words(heard) as f32, count_words(answer) as f32);
    if after > before * room.longest + SLACK || added > 2 && added as f32 > new_meant.len() as f32 * room.new
    {
        return kept("added words of its own");
    }
    let needed = if changed_mind { room.kept / 2.0 } else { room.kept };
    let shortest = if changed_mind { room.shortest / 2.0 } else { room.shortest };
    if after < before * shortest - SLACK
        || lost > 2 && (old_meant.len() - lost) as f32 / (old_meant.len() as f32) < needed
    {
        return kept("left out too much");
    }
    Ok(())
}

fn is_chatter(old: &[String], answer: &str) -> bool {
    let plain = |words: &[String]| words.join(" ").replace("can not", "can't").replace("cannot", "can't");
    let (start, heard) = (plain(&words(answer)), plain(old));
    CHATTER.iter().any(|c| {
        let c = c.replace(',', "");
        start.strip_prefix(&c).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
            && !heard.contains(&c)
    })
}

/// Hindi typed in Latin letters stays that way, and the other way round. A few letters from
/// another alphabet are a name or a brand.
fn changes_script(heard: &str, answer: &str) -> bool {
    let share = |text: &str| {
        let mut letters: HashMap<Script, usize> = HashMap::new();
        text.chars().filter_map(script).for_each(|s| *letters.entry(s).or_default() += 1);
        let all = letters.values().sum::<usize>().max(1);
        letters.into_iter().map(|(s, n)| (s, n as f32 / all as f32)).collect::<HashMap<_, _>>()
    };
    let before = share(heard);
    share(answer).into_iter().any(|(s, part)| part > 0.3 && before.get(&s).copied().unwrap_or(0.0) < 0.05)
}

fn has_meaning(word: &str) -> bool {
    !is_small(word) && !numbers::is_number(word)
}

/// The same word in another form: "meet" and "meeting", "realise" and "realize".
fn is_same_word(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let stem = a.chars().count().min(b.chars().count()).saturating_sub(3).max(3);
    let (mut x, mut y) = (a.chars(), b.chars());
    a.chars().count().abs_diff(b.chars().count()) <= 4
        && (0..stem).all(|_| matches!((x.next(), y.next()), (Some(p), Some(q)) if p == q))
}

fn is_answered(heard: &str, old: &[String], answer: &str, new: &[String], added: usize) -> bool {
    const MARKS: &[char] = &['?', '？', '؟'];
    let has = |list: &[&str], words: &[String]| words.iter().any(|w| list.contains(&w.as_str()));
    let opens = |list: &[&str], words: &[String]| words.first().is_some_and(|w| list.contains(&w.as_str()));
    let asks = heard.contains(MARKS) || opens(ASKING, old) || opens(ASKING_FIRST, old);
    if !asks {
        return false;
    }
    let yes_or_no = opens(YES_OR_NO, new) && !opens(YES_OR_NO, old);
    let asked_away = has(ASKING, old) && !has(ASKING, new);
    yes_or_no || !answer.contains(MARKS) && (asked_away || added > 0)
}

/// Web and mail addresses, in lower case.
fn addresses(text: &str) -> impl Iterator<Item = String> + '_ {
    const ENDINGS: &[&str] = &[
        ".com", ".org", ".net", ".io", ".dev", ".app", ".co", ".ai", ".de", ".in", ".uk", ".eu", ".fr",
        ".es", ".it", ".nl", ".br", ".edu", ".gov",
    ];
    text.split_whitespace().map(|w| fold(w.trim_matches(|c: char| !c.is_alphanumeric()))).filter(|w| {
        let host = w.split('/').next().unwrap_or(w);
        w.contains("://")
            || w.starts_with("www.")
            || w.contains('@') && w.contains('.')
            || ENDINGS.iter().any(|e| host.len() > e.len() && host.ends_with(e))
    })
}

/// Capitalised words inside sentences. In German, or when the engine capitalises everything, a
/// capital says nothing.
fn names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let (mut all, mut opens) = (0, true);
    for (piece, kind) in pieces(text) {
        match kind {
            Kind::Word => {
                all += 1;
                let word = fold(piece);
                if !opens
                    && starts_upper(piece)
                    && word.chars().count() > 2
                    && !is_common(&word)
                    && !numbers::is_number(&word)
                {
                    names.push(word);
                }
                opens = false;
            }
            Kind::Sign => opens = opens || piece.contains(['.', '!', '?', ':', '"', '“', '(']),
            Kind::Space => opens = opens || piece.contains('\n'),
        }
    }
    let telling = names.len() * 3 <= all || all <= 4;
    if telling && guess(&words(text)) != Some("de") {
        names
    } else {
        Vec::new()
    }
}

/// A model may correct a spelling, not swap a person.
fn is_same_name(name: &str, word: &str) -> bool {
    let (name, word) = (name.trim_end_matches("'s"), word.trim_end_matches("'s"));
    let one_letter_off = name.chars().next() == word.chars().next() && distance(name, word, 1) <= 1;
    one_letter_off || sound_of(name) == sound_of(word)
}

fn turns_around(old: &[String], new: &[String], changed_mind: bool) -> Option<&'static str> {
    let denies = |words: &[String]| words.iter().any(|w| NOT.contains(&w.as_str()) || w.ends_with("n't"));
    // "No" says it too, but it also opens a correction, so it only ever counts in favour.
    let has_no = |words: &[String]| words.iter().any(|w| w == "no");
    match (denies(old), denies(new)) {
        (true, false) if !has_no(new) && !changed_mind => Some("dropped a “not”"),
        (false, true) if !has_no(old) => Some("added a “not”"),
        _ => None,
    }
}
