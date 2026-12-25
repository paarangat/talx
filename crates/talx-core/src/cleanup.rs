//! The on-device rules: what happens to the words when no writing model is involved.

mod fillers;
mod finish;
mod line;
mod names;
mod repeats;
mod snippets;
mod spoken;
#[cfg(test)]
mod tests;

use crate::language::{base, guess};
use crate::text::words;
use crate::{marks, Change, ChangeReason, Mark, MarkKind, Snippet, Strength, Style, Word};
use line::Line;
pub(crate) use names::{distance, sound_of};

/// Everything the rules look at besides the words themselves.
#[derive(Clone, Debug)]
pub struct Context<'a> {
    pub strength: Strength,
    pub style: &'a Style,
    pub words: &'a [Word],
    pub snippets: &'a [Snippet],
    pub spoken_commands: bool,
    /// BCP 47 code when known; the rules only touch fillers of that language.
    pub language: Option<&'a str>,
    /// For {clipboard} in snippets.
    pub clipboard: Option<&'a str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cleaned {
    pub text: String,
    pub marks: Vec<Mark>,
    pub changes: Vec<Change>,
    /// "press enter" was said, or the style asks for it.
    pub press_enter: bool,
    /// "stop listening" was said (keep-listening mode).
    pub stop_listening: bool,
    /// "scratch that" was said with nothing before it: remove the previous piece.
    pub scratch_previous: bool,
    /// Ids whose use counters go up.
    pub used_words: Vec<String>,
    pub used_snippets: Vec<String>,
}

impl Cleaned {
    /// False when every word comes from a snippet: there is nothing for a writing model to do,
    /// and no reason to show it what the snippet says.
    pub fn has_own_words(&self) -> bool {
        let snippet = |m: &Mark| {
            self.changes.iter().any(|c| Some(c.id) == m.change && c.reason == ChangeReason::Snippet)
        };
        self.marks.iter().any(|m| m.kind != MarkKind::Removed && !snippet(m) && !words(&m.text).is_empty())
    }
}

/// Runs the rules. `Off` still applies the dictionary, snippets and spoken commands, because
/// those are things you asked for by name; it touches nothing else.
pub fn clean(heard: &str, cx: &Context) -> Cleaned {
    let mut line = Line::new(heard);
    let mut out = Cleaned { press_enter: cx.style.press_enter, ..Cleaned::default() };
    let language = cx.language.map(base).or_else(|| guess(&words(heard)));
    let tidies = cx.strength != Strength::Off;

    if cx.spoken_commands {
        spoken::follow(&mut line, &mut out, tidies);
    }
    // Before the repeats, or "C plus plus" would lose a plus.
    names::apply(&mut line, cx.words, tidies && language.is_none_or(|l| l == "en"), &mut out);
    if tidies {
        fillers::take_out(&mut line, language);
        repeats::take_out(&mut line, language);
    }
    snippets::apply(&mut line, cx, &mut out);
    if tidies {
        finish::tidy(&mut line, language);
        finish::style(&mut line, cx.style);
    }

    (out.text, out.marks, out.changes) = line.finish();
    out.press_enter &= !out.text.trim().is_empty() || !cx.style.press_enter;
    out
}

/// Joins a writing model's answer with what the rules did, so the marks run from the raw words
/// to the final text.
pub fn with_model_answer(heard: &str, rules: &Cleaned, answer: &str, cx: &Context) -> Cleaned {
    let mut line = Line::new(answer);
    let mut out = Cleaned { used_words: vec![], ..rules.clone() };
    // The model may have undone the spelling of a name or added the full stop again.
    names::apply(&mut line, cx.words, false, &mut out);
    finish::style(&mut line, cx.style);
    if out.used_words.is_empty() {
        out.used_words = rules.used_words.clone();
    }
    out.text = line.text();
    (out.marks, out.changes) = marks::compare_knowing(heard, &out.text, &rules.changes);
    out
}

/// Number of words, counting CJK and Thai text sensibly.
pub fn count_words(text: &str) -> u32 {
    crate::text::count_words(text)
}
