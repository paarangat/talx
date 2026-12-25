//! Capitals, blanks and the finishing touches a style asks for.

use super::line::{Is, Line};
use crate::language::{base, is_common};
use crate::text::{is_dense, starts_lower, starts_upper};
use crate::ChangeReason::{self, Capitals};
use crate::Style;

pub fn tidy(line: &mut Line, language: Option<&str>) {
    blanks(line, language);
    capitals(line, language);
}

fn blanks(line: &mut Line, language: Option<&str>) {
    let edit = line.begin(Capitals);
    while let Some(first) = line.first().filter(|&i| line.is(i) == Some(Is::Space)) {
        line.erase(first, edit);
    }
    while let Some(last) = line.last().filter(|&i| line.is(i) == Some(Is::Space)) {
        line.erase(last, edit);
    }
    // French puts a blank before "?", "!", ":" and ";".
    let french = language.map(base) == Some("fr");
    for i in 0..line.len() {
        if line.is(i) != Some(Is::Space) {
            continue;
        }
        let Some(next) = line.next(i) else { continue };
        match line.is(next) {
            Some(Is::Space | Is::Break) => line.erase(i, edit),
            Some(Is::Stop | Is::Pause)
                if matches!(line.at(next), "," | ".")
                    || !french && matches!(line.at(next), "?" | "!" | ";" | ":") =>
            {
                // ": )" and " .env" are not sentences.
                let alone =
                    line.next(next).is_none_or(|after| matches!(line.is(after), Some(Is::Space | Is::Break)));
                if alone {
                    line.erase(i, edit);
                }
            }
            _ if line.at(i).chars().count() > 1 && line.at(i).chars().all(|c| c == ' ') => {
                line.write(i, " ", edit)
            }
            _ => {}
        }
    }
}

fn capitals(line: &mut Line, language: Option<&str>) {
    let words = line.words();
    // Some engines write no capitals at all; the others know better than these rules.
    let bare = !words.iter().any(|&i| starts_upper(line.at(i)));
    let english = language.map(base) == Some("en");
    for (n, &i) in words.iter().enumerate() {
        // Your dictionary and your snippets are written the way you wrote them.
        if matches!(line.reason(i), Some(ChangeReason::Dictionary | ChangeReason::Snippet))
            || !is_plain(line, i)
        {
            continue;
        }
        let opens = n == 0 && line.opens(i) || bare && line.opens(i);
        let myself = english && matches!(line.word(i).as_str(), "i" | "i'm" | "i'll" | "i've" | "i'd");
        if (opens || myself) && starts_lower(line.at(i)) {
            let edit = line.begin(Capitals);
            line.raise(i, edit);
        }
    }
}

/// Not "iPhone", not the start of "example.com" or "mail@…".
fn is_plain(line: &Line, i: usize) -> bool {
    let word = line.at(i);
    let glued = line.next(i).is_some_and(|k| matches!(line.at(k), "@" | "/" | "\\" | "_" | "="));
    !glued && !word.contains('.') && !word.chars().skip(1).any(char::is_uppercase)
}

pub fn style(line: &mut Line, style: &Style) {
    if style.drop_final_stop {
        drop_final_stop(line);
    }
    if style.lower_case {
        for i in line.words() {
            let word = line.word(i);
            let keep =
                word == "i" || word.starts_with("i'") || line.reason(i) == Some(ChangeReason::Dictionary);
            if !keep && starts_upper(line.at(i)) && is_plain(line, i) && is_common(&word) && line.opens(i) {
                let edit = line.begin(Capitals);
                line.lower(i, edit);
            }
        }
    }
}

/// Only for a single sentence: in a longer text the last one would look unfinished.
fn drop_final_stop(line: &mut Line) {
    let Some(last) = line.last().filter(|&i| matches!(line.at(i), "." | "。" | "।")) else { return };
    let more = (0..last).any(|i| matches!(line.is(i), Some(Is::Stop | Is::Break)));
    let short_form = line.prev(last).is_some_and(|i| line.at(i).contains('.'));
    let has_words = line.prev(last).is_some_and(|i| line.is_word(i) || line.at(i).chars().any(is_dense));
    if !more && !short_form && has_words {
        let edit = line.begin(Capitals);
        line.erase(last, edit);
    }
}
