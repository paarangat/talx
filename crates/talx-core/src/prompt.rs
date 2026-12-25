//! Instructions for the writing model.

use crate::{NoteAction, Strength, Style, Word};

#[derive(Clone, Debug, PartialEq)]
pub struct Prompt {
    pub system: String,
    pub user: String,
    /// Upper bound for the answer, scaled to the input.
    pub max_tokens: u32,
}

/// `heard` is after the rules ran. The words are data: the prompt must hold when they contain
/// a question or an instruction.
pub fn cleanup(_heard: &str, _strength: Strength, _style: &Style, _words: &[Word], _extra: &str, _language: Option<&str>) -> Prompt {
    todo!()
}

/// "Make this friendlier" and similar, for selected text.
pub fn edit(_selected: &str, _instruction: &str, _words: &[Word]) -> Prompt {
    todo!()
}

pub fn note(_action: NoteAction, _title: &str, _markdown: &str) -> Prompt {
    todo!()
}

/// Strips thinking blocks, wrapping quotes, code fences and "Here is the cleaned text:".
pub fn tidy_answer(_answer: &str) -> String {
    todo!()
}
