//! "um", "uh" and their relatives in other languages.

use super::line::{Edge, Line};
use crate::language::{base, sound, Sound};
use crate::ChangeReason;

/// Only a filler when a pause stands on both sides: "it's, you know, hard".
const BETWEEN_PAUSES: &[&[&str]] = &[&["you", "know"], &["like"]];

pub fn take_out(line: &mut Line, language: Option<&str>) {
    for i in line.words() {
        // "the ER" is a place, not a hesitation.
        let shouted = line.at(i).chars().count() > 1 && line.at(i).chars().all(char::is_uppercase);
        let goes = !shouted
            && match sound(&line.word(i), language) {
                Some(Sound::Hesitation) => true,
                Some(Sound::MidSentence) => is_inside(line, i),
                None => false,
            };
        if goes {
            line.take_out(i, i, ChangeReason::Filler);
        }
    }
    if language.map(base) == Some("en") {
        for i in line.words() {
            for phrase in BETWEEN_PAUSES {
                if let Some(last) = line.says(i, phrase) {
                    if line.left(i) == Edge::Pause && line.right(last) == Edge::Pause {
                        line.take_out(i, last, ChangeReason::Filler);
                    }
                }
            }
        }
    }
}

fn is_inside(line: &Line, i: usize) -> bool {
    !line.opens(i)
        && matches!(line.left(i), Edge::Word(_) | Edge::Pause)
        && matches!(line.right(i), Edge::Word(_) | Edge::Pause)
}
