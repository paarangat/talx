//! The marked-up view: what changed between the words heard and the text written.

use crate::{Change, Mark};

/// Word-level comparison. Neighbouring removals and additions become one change.
pub fn compare(_heard: &str, _written: &str) -> (Vec<Mark>, Vec<Change>) {
    todo!()
}

/// The final text of a marked-up run, spaces included.
pub fn text_of(_marks: &[Mark]) -> String {
    todo!()
}

/// Undoes one change and returns the new text, marks and remaining changes.
pub fn put_back(_marks: &[Mark], _changes: &[Change], _change_id: u32) -> (String, Vec<Mark>, Vec<Change>) {
    todo!()
}
