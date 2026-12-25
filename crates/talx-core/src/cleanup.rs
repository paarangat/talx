//! The on-device rules: what happens to the words when no writing model is involved.

use crate::{Change, Mark, Snippet, Strength, Style, Word};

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

/// Runs the rules. `Off` still applies the dictionary, snippets and spoken commands, because
/// those are things you asked for by name; it touches nothing else.
pub fn clean(_heard: &str, _cx: &Context) -> Cleaned {
    todo!()
}

/// Joins a writing model's answer with what the rules did, so the marks run from the raw words
/// to the final text.
pub fn with_model_answer(_heard: &str, _rules: &Cleaned, _answer: &str, _cx: &Context) -> Cleaned {
    todo!()
}

/// Number of words, counting CJK and Thai text sensibly.
pub fn count_words(text: &str) -> u32 {
    crate::text::count_words(text)
}
