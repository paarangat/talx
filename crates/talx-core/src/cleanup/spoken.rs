//! Spoken commands: "new line", "scratch that", "press enter", "question mark" and the rest.
//!
//! A command is only a command when it cannot be part of the sentence. "The period of time",
//! "a new line of shoes" and "scratch that itch" stay as they are.

use super::line::{Edge, Is, Line};
use super::Cleaned;
use crate::language::is_common;
use crate::text::starts_upper;
use crate::ChangeReason::{Command, Correction};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Break(&'static str),
    Sign(&'static str),
    Open(&'static str),
    Close(&'static str),
    Enter,
    StopListening,
    Scratch,
}

struct Spoken {
    say: &'static [&'static str],
    does: Does,
    /// The word is common in ordinary sentences too, so it needs a pause around it, or a text
    /// without any signs, which means the engine leaves them to you.
    doubtful: bool,
    not_after: &'static [&'static str],
    not_before: &'static [&'static str],
}

/// Two words in another language; an article in front still makes them ordinary words.
const fn foreign(say: &'static [&'static str], line: &'static str) -> Spoken {
    Spoken { not_after: FOREIGN_ARTICLES, ..command(say, Does::Break(line)) }
}

const fn command(say: &'static [&'static str], does: Does) -> Spoken {
    Spoken { say, does, doubtful: false, not_after: &[], not_before: &[] }
}

/// After one of these the word is a thing somebody talks about.
const ARTICLES: &[&str] = &[
    "a", "an", "the", "this", "another", "each", "every", "any", "your", "our", "my", "their", "its", "his",
    "her", "one", "no", "of", "with", "word", "words", "say", "said", "says", "called", "type", "typed",
    "typing", "use", "using", "insert", "add", "adds", "added", "adding", "missing", "extra", "some",
    "first", "last", "whole",
];
const VERBS: &[&str] = &[
    "is", "was", "are", "were", "of", "for", "in", "that", "which", "has", "at", "key", "symbol", "sign",
    "or",
];

const NEW_LINE: Spoken = Spoken {
    not_after: &[
        "start", "starts", "open", "launch", "launched", "entire", "brand", "next", "second", "to", "in",
        "on",
    ],
    not_before: &[
        "item",
        "items",
        "character",
        "characters",
        "break",
        "breaks",
        "manager",
        "with",
        "from",
        "to",
        "will",
    ],
    ..command(&["new", "line"], Does::Break("\n"))
};
const PERSON: &[&str] = &[
    "to", "i", "you", "we", "they", "people", "can", "can't", "don't", "could", "would", "let's", "just",
    "and", "or", "not", "should", "must", "will", "then", "never", "always", "if", "when", "after", "before",
    "didn't", "won't",
];

const COMMANDS: &[Spoken] = &[
    NEW_LINE,
    Spoken { say: &["next", "line"], not_after: &["the", "to"], ..NEW_LINE },
    Spoken { say: &["new", "paragraph"], does: Does::Break("\n\n"), ..NEW_LINE },
    Spoken { say: &["next", "paragraph"], does: Does::Break("\n\n"), ..NEW_LINE },
    Spoken { not_after: PERSON, ..command(&["press", "enter"], Does::Enter) },
    Spoken { not_after: PERSON, ..command(&["hit", "enter"], Does::Enter) },
    command(&["please", "stop", "listening"], Does::StopListening),
    Spoken { not_after: PERSON, ..command(&["stop", "listening"], Does::StopListening) },
    Spoken {
        not_after: PERSON,
        not_before: &["itch", "off", "surface", "one", "idea", "from", "item", "part", "with", "line", "and"],
        ..command(&["scratch", "that"], Does::Scratch)
    },
    Spoken {
        not_after: PERSON,
        not_before: &["one", "idea", "from", "item", "part", "with", "line", "and"],
        ..command(&["strike", "that"], Does::Scratch)
    },
    Spoken {
        not_after: &["big", "huge"],
        not_before: &["over", "on", "about"],
        ..command(&["question", "mark"], Does::Sign("?"))
    },
    command(&["exclamation", "mark"], Does::Sign("!")),
    command(&["exclamation", "point"], Does::Sign("!")),
    Spoken { not_before: &["at"], ..command(&["full", "stop"], Does::Sign(".")) },
    Spoken {
        doubtful: true,
        not_after: &[
            "trial",
            "grace",
            "notice",
            "waiting",
            "time",
            "free",
            "lunch",
            "class",
            "school",
            "study",
            "test",
            "cooling",
            "payback",
            "transition",
            "rest",
            "reporting",
            "accounting",
            "long",
            "short",
            "same",
            "given",
            "historical",
            "probation",
            "billing",
            "that",
            "third",
            "second",
            "extended",
            "dry",
            "busy",
            "quiet",
            "difficult",
            "over",
            "per",
        ],
        not_before: &["between", "from", "when", "where", "piece", "pains", "after", "before", "and"],
        ..command(&["period"], Does::Sign("."))
    },
    Spoken {
        not_after: &["oxford", "serial", "inverted", "after", "before", "and", "that"],
        not_before: &["separated", "delimited", "splice", "after", "before", "and", "here", "there"],
        ..command(&["comma"], Does::Sign(","))
    },
    Spoken { not_before: &["and"], ..command(&["semicolon"], Does::Sign(";")) },
    Spoken {
        doubtful: true,
        not_after: &["and", "that", "healthy"],
        not_before: &["cancer", "cleanse", "surgery", "and", "cells", "health"],
        ..command(&["colon"], Does::Sign(":"))
    },
    command(&["dot", "dot", "dot"], Does::Sign("…")),
    command(&["open", "quote"], Does::Open("\"")),
    command(&["open", "quotes"], Does::Open("\"")),
    command(&["close", "quote"], Does::Close("\"")),
    command(&["close", "quotes"], Does::Close("\"")),
    command(&["end", "quote"], Does::Close("\"")),
    command(&["unquote"], Does::Close("\"")),
    command(&["quote"], Does::Open("\"")),
    command(&["open", "parenthesis"], Does::Open("(")),
    command(&["close", "parenthesis"], Does::Close(")")),
    command(&["open", "bracket"], Does::Open("(")),
    command(&["close", "bracket"], Does::Close(")")),
    command(&["open", "brackets"], Does::Open("(")),
    command(&["close", "brackets"], Does::Close(")")),
    foreign(&["neue", "zeile"], "\n"),
    foreign(&["neuer", "absatz"], "\n\n"),
    foreign(&["nueva", "línea"], "\n"),
    foreign(&["nuevo", "párrafo"], "\n\n"),
    foreign(&["nouvelle", "ligne"], "\n"),
    foreign(&["nouveau", "paragraphe"], "\n\n"),
    foreign(&["nuova", "riga"], "\n"),
    foreign(&["nuovo", "paragrafo"], "\n\n"),
    foreign(&["nova", "linha"], "\n"),
    foreign(&["novo", "parágrafo"], "\n\n"),
    foreign(&["nieuwe", "regel"], "\n"),
    foreign(&["nieuwe", "alinea"], "\n\n"),
    foreign(&["nayi", "line"], "\n"),
    foreign(&["नई", "लाइन"], "\n"),
    foreign(&["नया", "पैराग्राफ"], "\n\n"),
];
const FOREIGN_ARTICLES: &[&str] = &[
    "eine", "die", "der", "ein", "einen", "una", "la", "un", "el", "une", "le", "uma", "a", "um", "o", "een",
    "de", "ek", "एक",
];

/// After "Dear Anna," the comma stays when a new line follows.
const LETTER_WORDS: &[&str] = &[
    "dear",
    "hi",
    "hello",
    "hey",
    "good",
    "best",
    "kind",
    "regards",
    "thanks",
    "thank",
    "cheers",
    "sincerely",
    "yours",
    "liebe",
    "lieber",
    "hallo",
    "querida",
    "querido",
    "hola",
    "chère",
    "cher",
    "bonjour",
    "caro",
    "cara",
    "ciao",
    "olá",
    "beste",
    "namaste",
];

/// Follows the commands in `line`. `dress` allows a capital after a new line or a full stop.
pub fn follow(line: &mut Line, out: &mut Cleaned, dress: bool) {
    let signs = (0..line.len()).any(|i| matches!(line.is(i), Some(Is::Stop | Is::Pause)));
    let mut opened: Option<(usize, usize, &'static str)> = None;
    let mut next = 0;
    for i in line.words() {
        if i < next || !line.is_word(i) {
            continue;
        }
        let Some((last, spoken)) = COMMANDS.iter().find_map(|c| Some((line.says(i, c.say)?, c))) else {
            continue;
        };
        next = last + 1;
        match spoken.does {
            // Quotes and brackets come in pairs; one alone is a word.
            Does::Open(sign) => opened = Some((i, last, sign)),
            Does::Close(sign) => {
                if let Some((from, to, open)) = opened.filter(|(_, _, o)| partner(o) == sign) {
                    enclose(line, (from, to, open), (i, last, sign));
                    opened = None;
                }
            }
            _ if !is_meant(line, i, last, spoken, signs) => {}
            Does::Break(text) => new_line(line, i, last, text, dress),
            Does::Sign(sign) => write_sign(line, i, last, sign, dress),
            Does::Scratch => scratch(line, i, last, out),
            Does::Enter => {
                out.press_enter = true;
                line.take_out(i, last, Command);
            }
            Does::StopListening => {
                out.stop_listening = true;
                line.take_out(i, last, Command);
            }
        }
    }
}

fn partner(open: &str) -> &str {
    if open == "(" {
        ")"
    } else {
        open
    }
}

fn is_meant(line: &Line, from: usize, to: usize, spoken: &Spoken, signs: bool) -> bool {
    let (left, right) = (line.left(from), line.right(to));
    // These act on what was said before, so nothing may follow.
    if matches!(spoken.does, Does::Enter | Does::StopListening) && line.words().iter().any(|&w| w > to) {
        return false;
    }
    // A sign needs something to stand behind.
    if matches!(spoken.does, Does::Sign(_)) && matches!(left, Edge::End | Edge::Break) {
        return false;
    }
    if left.is_gap() && right.is_gap() {
        return true;
    }
    if spoken.doubtful && signs {
        return false;
    }
    let after = |w: usize| {
        let word = line.word(w);
        let word = word.as_str();
        spoken.not_after.contains(&word) || ARTICLES.contains(&word)
    };
    let before = |w: usize| {
        let word = line.word(w);
        spoken.not_before.contains(&word.as_str()) || VERBS.contains(&word.as_str())
    };
    !matches!(left, Edge::Word(w) if after(w)) && !matches!(right, Edge::Word(w) if before(w))
}

fn new_line(line: &mut Line, from: usize, to: usize, text: &str, dress: bool) {
    let edit = line.begin(Command);
    line.erase_left(from, &[Is::Space], edit);
    if line.left(from) == Edge::Pause && !is_letter_line(line, from) {
        line.erase_left(from, &[Is::Pause], edit);
    }
    for i in from..=to {
        line.erase(i, edit);
    }
    line.write(from, text, edit);
    line.erase_right(to, &[Is::Stop, Is::Pause], edit);
    line.erase_right(to, &[Is::Space], edit);
    if let Some(next) = line.next(to).filter(|&n| dress && line.is_word(n)) {
        line.raise(next, edit);
    }
}

/// "Dear Anna," or "Best regards,": short, and begins like a letter.
fn is_letter_line(line: &Line, end: usize) -> bool {
    let words: Vec<usize> = (0..end)
        .rev()
        .take_while(|&k| !matches!(line.is(k), Some(Is::Break | Is::Stop)))
        .filter(|&k| line.is_word(k))
        .collect();
    words.len() <= 4 && words.last().is_some_and(|&w| LETTER_WORDS.contains(&line.word(w).as_str()))
}

fn write_sign(line: &mut Line, from: usize, to: usize, sign: &str, dress: bool) {
    let edit = line.begin(Command);
    let split = line.left(from) == Edge::Stop || line.right(to) == Edge::Stop;
    line.erase_left(from, &[Is::Space], edit);
    line.erase_left(from, &[Is::Stop, Is::Pause], edit);
    for i in from..=to {
        line.erase(i, edit);
    }
    line.write(from, sign, edit);
    line.erase_right(to, &[Is::Stop, Is::Pause], edit);
    let Edge::Word(next) = line.right(to) else { return };
    let ends = matches!(sign, "." | "?" | "!");
    if ends && dress {
        line.raise(next, edit);
    } else if !ends && split && starts_upper(line.at(next)) {
        // The engine took the pause for the end of a sentence.
        let word = line.word(next);
        if word != "i" && !word.starts_with("i'") && is_common(&word) {
            line.lower(next, edit);
        }
    }
}

type Quote = (usize, usize, &'static str);

fn enclose(line: &mut Line, open: Quote, close: Quote) {
    let edit = line.begin(Command);
    let (from, to, sign) = open;
    for i in from..=to {
        line.erase(i, edit);
    }
    line.write(from, sign, edit);
    line.erase_right(to, &[Is::Pause, Is::Stop], edit);
    line.erase_right(to, &[Is::Space], edit);

    let (from, to, sign) = close;
    line.erase_left(from, &[Is::Space], edit);
    line.erase_left(from, &[Is::Pause], edit);
    for i in from..=to {
        line.erase(i, edit);
    }
    line.write(from, sign, edit);
}

/// Takes back what was said since the last full stop; with nothing said before, the piece
/// before this one.
fn scratch(line: &mut Line, from: usize, to: usize, out: &mut Cleaned) {
    let words = line.words();
    let before: Vec<usize> = words.into_iter().filter(|&w| w < from).collect();
    let Some(&end) = before.last() else {
        out.scratch_previous = true;
        line.take_out(from, to, Correction);
        return;
    };
    let mut start = end;
    for &w in before.iter().rev() {
        start = w;
        if line.opens(w) {
            break;
        }
    }
    line.take_out(start, to, Correction);
}
