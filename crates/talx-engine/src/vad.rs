//! Finds speech, so silence is never sent to an engine that would invent words for it.

/// Sample ranges with speech, padded by 200 ms and merged. Empty means nobody spoke.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speech {
    pub start: usize,
    pub end: usize,
}
