//! The little Talx knows about languages: which sounds are only hesitation, which small words
//! tell a language apart, and which English words are too ordinary to be a misheard name.

use crate::text::{is_dense, is_unspaced};
use std::collections::HashSet;
use std::sync::OnceLock;

/// The language part of a BCP 47 code: "en-GB" → "en".
pub fn base(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or(code)
}

/// What a sound is worth in one language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// Never a word: gone wherever it stands.
    Hesitation,
    /// Often an answer or a question ("Hmm?", "eh?"): gone only in the middle of a sentence.
    MidSentence,
}

/// Sounds that are a word in no language Talx knows rules for.
const EVERYWHERE: &[&str] = &[
    "uh",
    "uhh",
    "uhhh",
    "uhm",
    "uhmm",
    "umm",
    "ummm",
    "erm",
    "ermm",
    "ehm",
    "ähm",
    "äh",
    "ähh",
    "öhm",
    "euhm",
    "hmm",
    "hmmm",
    "mmm",
    "उम्म",
    "अम्म",
];

/// "um" is "a" in Portuguese and "at" in German, "er" is "he" in German, "eh" is "is" to an
/// Italian who drops an accent: these need the language.
const BY_LANGUAGE: &[(&str, &[&str], &[&str])] = &[
    ("en", &["um", "er"], &["hm", "eh"]),
    ("de", &["öh", "ääh", "ehem"], &["hm"]),
    ("es", &["eeh", "eem", "mmm"], &["eh", "em"]),
    ("fr", &["euh", "heu", "euuh"], &["hum", "hein"]),
    ("it", &["eeh", "um"], &["eh", "mh"]),
    ("pt", &["ãh", "ahn", "hã", "éé"], &["hum", "eh"]),
    ("hi", &["उम", "अं", "हम्म", "um"], &["hm"]),
    ("nl", &["eh", "euh", "ehh", "um"], &["hm"]),
    ("ru", &["эм", "эмм", "эээ", "ммм"], &["хм"]),
    ("sv", &["eh", "öh"], &["hm"]),
];

/// Sounds in [`EVERYWHERE`] that can also be an answer.
const ALSO_ANSWERS: &[&str] = &["hmm", "hmmm", "mmm"];

/// `word` in lower case.
pub fn sound(word: &str, language: Option<&str>) -> Option<Sound> {
    if ALSO_ANSWERS.contains(&word) {
        return Some(Sound::MidSentence);
    }
    if EVERYWHERE.contains(&word) {
        return Some(Sound::Hesitation);
    }
    let code = base(language?);
    let (_, always, mid) = BY_LANGUAGE.iter().find(|(l, ..)| *l == code)?;
    if always.contains(&word) {
        Some(Sound::Hesitation)
    } else {
        mid.contains(&word).then_some(Sound::MidSentence)
    }
}

/// Hesitation in any language; used to name a change, never to make one.
pub fn is_hesitation(word: &str) -> bool {
    EVERYWHERE.contains(&word) || BY_LANGUAGE.iter().any(|(_, a, b)| a.contains(&word) || b.contains(&word))
}

/// Small words that hardly occur outside their language. Shared ones ("die", "no", "de") are
/// left out, or listed under both.
const SMALL_WORDS: &[(&str, &[&str])] = &[
    (
        "en",
        &[
            "the", "and", "is", "of", "to", "that", "it", "you", "for", "this", "with", "we", "have", "are",
            "was", "what", "can", "i", "my", "please", "be", "not", "do", "they", "at", "but", "how", "it's",
            "don't", "i'm", "will", "would", "should", "your", "our", "let's", "just", "yes", "yeah",
        ],
    ),
    (
        "de",
        &[
            "der", "die", "das", "und", "ist", "nicht", "ich", "wir", "ein", "eine", "zu", "mit", "auf",
            "für", "sie", "es", "dass", "auch", "von", "den", "dem", "wie", "kannst", "bitte", "haben",
            "wird", "noch", "aber", "er",
        ],
    ),
    (
        "es",
        &[
            "el", "los", "las", "que", "y", "es", "una", "por", "con", "para", "del", "lo", "pero", "está",
            "muy", "como", "más", "yo", "usted", "hola", "puedes", "también", "qué", "cuando", "mañana",
        ],
    ),
    (
        "fr",
        &[
            "le", "les", "des", "et", "est", "une", "que", "pas", "je", "vous", "nous", "pour", "dans", "ce",
            "avec", "sur", "qui", "c'est", "mais", "il", "elle", "tu", "du", "au", "bonjour", "être", "oui",
        ],
    ),
    (
        "it",
        &[
            "il", "che", "di", "è", "non", "una", "per", "con", "sono", "gli", "della", "anche", "ma",
            "questo", "ci", "del", "come", "ciao", "però", "io", "più", "puoi", "domani", "perché",
        ],
    ),
    (
        "pt",
        &[
            "o", "os", "que", "não", "uma", "com", "para", "do", "da", "em", "você", "é", "mas", "eu",
            "isso", "muito", "por", "está", "também", "então", "ao", "dos", "obrigado", "amanhã",
        ],
    ),
    (
        "nl",
        &[
            "het", "een", "en", "ik", "niet", "van", "dat", "je", "wij", "met", "voor", "maar", "zijn",
            "ook", "dit", "naar", "wat", "kun", "deze", "hebben", "morgen", "bij", "heb", "jullie",
        ],
    ),
    (
        "hi",
        &[
            "hai", "hain", "nahi", "kya", "mein", "aur", "ko", "ka", "ki", "ke", "se", "bhi", "toh", "yeh",
            "woh", "hum", "tum", "aap", "kar", "karna", "raha", "rahi", "abhi", "kal", "mujhe", "haan",
            "accha", "thoda",
        ],
    ),
];

/// Says next to nothing by itself, in any language Talx knows. Loose talk belongs here too: a
/// writing model may drop "basically" without losing anything.
pub fn is_small(word: &str) -> bool {
    const LOOSE: &[&str] = &[
        "so",
        "well",
        "like",
        "really",
        "actually",
        "basically",
        "literally",
        "maybe",
        "gonna",
        "wanna",
        "gotta",
        "going",
        "kind",
        "kinda",
        "sort",
        "okay",
        "ok",
        "right",
        "then",
        "also",
        "very",
        "thing",
        "things",
        "stuff",
        "guess",
        "think",
        "mean",
        "know",
        "want",
        "there",
        "here",
        "about",
        "from",
        "than",
        "could",
        "has",
        "had",
        "does",
        "did",
        "been",
        "were",
        "them",
        "he",
        "she",
        "his",
        "her",
        "him",
        "its",
        "their",
        "some",
        "any",
        "all",
        "get",
        "got",
        "let",
        "halt",
        "eben",
        "mal",
        "pues",
        "bueno",
        "donc",
        "enfin",
        "allora",
        "então",
        "matlab",
        "yaar",
    ];
    word.len() < 3 || LOOSE.contains(&word) || SMALL_WORDS.iter().any(|(_, small)| small.contains(&word))
}

/// Votes needed before an unlabelled text counts as one language.
const ENOUGH_VOTES: usize = 2;

/// The language of lower-case words, when small words or the script give it away.
pub fn guess(words: &[String]) -> Option<&'static str> {
    if let Some(language) = words.iter().flat_map(|w| w.chars()).find_map(language_of_script) {
        return Some(language);
    }
    let mut votes: Vec<(usize, &str)> = SMALL_WORDS
        .iter()
        .map(|(language, small)| (words.iter().filter(|w| small.contains(&w.as_str())).count(), *language))
        .collect();
    votes.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let clear = votes[0].0 >= ENOUGH_VOTES && votes[0].0 > votes[1].0;
    // "um yes" has only one small word, which is enough when nothing speaks against it.
    let only = votes[0].0 == 1 && votes[1].0 == 0 && words.len() <= 4;
    (clear || only).then_some(votes[0].1)
}

fn language_of_script(c: char) -> Option<&'static str> {
    match c {
        '\u{0900}'..='\u{097F}' => Some("hi"),
        '\u{3040}'..='\u{30FF}' => Some("ja"),
        '\u{0400}'..='\u{04FF}' => Some("ru"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Script {
    Latin,
    Devanagari,
    Arabic,
    Cyrillic,
    Greek,
    Hebrew,
    Hangul,
    /// Han, Hiragana and Katakana together, since Japanese mixes all three.
    East,
    Unspaced,
    Other,
}

pub fn script(c: char) -> Option<Script> {
    if !c.is_alphabetic() {
        return None;
    }
    Some(match c {
        'a'..='z' | 'A'..='Z' | '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}' => Script::Latin,
        '\u{0900}'..='\u{097F}' => Script::Devanagari,
        '\u{0600}'..='\u{077F}' | '\u{FB50}'..='\u{FEFC}' => Script::Arabic,
        '\u{0400}'..='\u{052F}' => Script::Cyrillic,
        '\u{0370}'..='\u{03FF}' => Script::Greek,
        '\u{0590}'..='\u{05FF}' => Script::Hebrew,
        '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' => Script::Hangul,
        '\u{30A0}'..='\u{30FF}' => Script::East,
        c if is_dense(c) => Script::East,
        c if is_unspaced(c) => Script::Unspaced,
        _ => Script::Other,
    })
}

/// An everyday English word or a form of one, in lower case. The dictionary never replaces one
/// because it merely sounds like a name.
pub fn is_common(word: &str) -> bool {
    static COMMON: OnceLock<HashSet<&'static str>> = OnceLock::new();
    let common = COMMON.get_or_init(|| include_str!("data/common_en.txt").split_whitespace().collect());
    let known = |w: &str| common.contains(w);
    if known(word) || word.ends_with("n't") {
        return true;
    }
    if let Some((stem, _)) = word.split_once('\'') {
        return known(stem);
    }
    ["s", "es", "ed", "d", "ing", "ly", "er", "est"].iter().any(|ending| {
        let Some(stem) = word.strip_suffix(ending).filter(|s| s.len() >= 3) else { return false };
        // "running" → "run", "making" → "make", "tried" → "try"
        let doubled = stem.as_bytes().last_chunk::<2>().is_some_and(|[a, b]| a == b);
        known(stem)
            || doubled && known(&stem[..stem.len() - 1])
            || matches!(*ending, "ing" | "er" | "est") && known(&format!("{stem}e"))
            || stem.strip_suffix('i').is_some_and(|s| known(&format!("{s}y")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::words;

    #[test]
    fn hesitation_depends_on_the_language() {
        assert_eq!(sound("um", Some("en-GB")), Some(Sound::Hesitation));
        for language in [Some("pt"), Some("de"), None] {
            assert_eq!(sound("um", language), None, "{language:?}");
        }
        assert_eq!(sound("er", Some("de")), None);
        assert_eq!(sound("eh", Some("it")), Some(Sound::MidSentence));
    }

    #[test]
    fn everyday_words_in_all_their_forms() {
        for word in ["run", "running", "making", "tried", "calls", "we're", "don't", "quickly", "biggest"] {
            assert!(is_common(word), "{word}");
        }
        for word in ["kubectl", "priya", "pria", "ilya", "versel", "john", "priya's", "é", "日本"] {
            assert!(!is_common(word), "{word}");
        }
    }

    #[test]
    fn small_words_give_the_language_away() {
        for (text, language) in [
            ("um can you send it to the team", Some("en")),
            ("ich habe um drei einen Termin und das ist gut", Some("de")),
            ("eu tenho um problema com isso", Some("pt")),
            ("no puedes hacer eso pero está bien", Some("es")),
            ("je ne sais pas mais c'est bien", Some("fr")),
            ("ik heb het niet gezien", Some("nl")),
            ("kal meeting hai toh aap aa jana", Some("hi")),
            ("मैं कल आऊँगा", Some("hi")),
            ("um yes", Some("en")),
            ("Priya Kubernetes", None),
        ] {
            assert_eq!(guess(&words(text)), language, "{text}");
        }
    }
}
