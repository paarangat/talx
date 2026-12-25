//! The words while they are being cleaned. Every piece remembers how it was heard, so the marks
//! come out right whatever the rules do and in whatever order.

use crate::marks::{settle, Run};
use crate::text::{capitalised, fold, kind_of, lowered_first, pieces, starts_lower, starts_upper, Kind};
use crate::{Change, ChangeReason, Mark, MarkKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Word,
    Space,
    /// A blank with a new line in it.
    Break,
    /// Ends a sentence.
    Stop,
    /// Comma and its relatives.
    Pause,
    /// Quotes, brackets, symbols, emoji.
    Other,
}

/// What stands next to a word, blanks aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The beginning or the end of the text.
    End,
    Break,
    Stop,
    Pause,
    Word(usize),
    Other,
}

impl Edge {
    /// A pause was heard or written here.
    pub fn is_gap(self) -> bool {
        !matches!(self, Edge::Word(_) | Edge::Other)
    }
}

struct Piece {
    heard: String,
    /// `None` while nothing changed; empty when taken out.
    now: Option<String>,
    /// 1-based, 0 for none.
    edit: u32,
}

#[derive(Default)]
pub struct Line {
    pieces: Vec<Piece>,
    reasons: Vec<ChangeReason>,
}

/// A full stop after one of these does not end a sentence.
const SHORT_FORMS: &[&str] = &[
    "dr", "mr", "mrs", "ms", "prof", "st", "vs", "approx", "no", "nr", "e.g", "i.e", "a.m", "p.m", "z.b",
    "bzw", "ca", "sr", "sra",
];

const OPENING: &[char] = &['"', '\'', '“', '„', '«', '‘', '(', '[', '{', '¿', '¡', '「', '『'];

fn what(text: &str) -> Is {
    match kind_of(text) {
        Kind::Word => Is::Word,
        Kind::Space if text.contains('\n') => Is::Break,
        Kind::Space => Is::Space,
        Kind::Sign if text.chars().all(|c| ".!?…。！？؟।".contains(c)) => Is::Stop,
        Kind::Sign if text.chars().all(|c| ",;:–—、，；：،".contains(c)) => Is::Pause,
        Kind::Sign => Is::Other,
    }
}

impl Line {
    pub fn new(heard: &str) -> Self {
        let pieces = pieces(heard).map(|(p, _)| Piece { heard: p.to_string(), now: None, edit: 0 }).collect();
        Line { pieces, reasons: Vec::new() }
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// The piece as it stands now; empty when it was taken out.
    pub fn at(&self, i: usize) -> &str {
        let piece = &self.pieces[i];
        piece.now.as_deref().unwrap_or(&piece.heard)
    }

    /// `None` when the piece was taken out.
    pub fn is(&self, i: usize) -> Option<Is> {
        let text = self.at(i);
        (!text.is_empty()).then(|| what(text))
    }

    pub fn is_word(&self, i: usize) -> bool {
        self.is(i) == Some(Is::Word)
    }

    /// The word for comparing: lower case, plain apostrophes.
    pub fn word(&self, i: usize) -> String {
        fold(self.at(i))
    }

    /// Why this piece was changed, if it was.
    pub fn reason(&self, i: usize) -> Option<ChangeReason> {
        (self.pieces[i].edit > 0).then(|| self.reasons[self.pieces[i].edit as usize - 1])
    }

    pub fn next(&self, i: usize) -> Option<usize> {
        (i + 1..self.len()).find(|&k| !self.at(k).is_empty())
    }

    pub fn prev(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|&k| !self.at(k).is_empty())
    }

    /// All words there are now, in order.
    pub fn words(&self) -> Vec<usize> {
        (0..self.len()).filter(|&i| self.is_word(i)).collect()
    }

    /// The last word of `phrase` when it is said from word `i` on, with only blanks or hyphens
    /// in between.
    pub fn says<S: AsRef<str>>(&self, i: usize, phrase: &[S]) -> Option<usize> {
        let mut at = i;
        for (n, word) in phrase.iter().enumerate() {
            if n > 0 {
                let gap = self.next(at)?;
                at = if self.is(gap) == Some(Is::Space) || self.at(gap) == "-" {
                    self.next(gap)?
                } else {
                    return None;
                };
            }
            if !self.is_word(at) || self.word(at) != word.as_ref() {
                return None;
            }
        }
        Some(at)
    }

    pub fn first(&self) -> Option<usize> {
        (0..self.len()).find(|&i| !self.at(i).is_empty())
    }

    pub fn last(&self) -> Option<usize> {
        self.prev(self.len())
    }

    pub fn text(&self) -> String {
        (0..self.len()).map(|i| self.at(i)).collect()
    }

    fn edge(&self, mut i: Option<usize>, step: impl Fn(&Self, usize) -> Option<usize>) -> Edge {
        while let Some(k) = i {
            match self.is(k) {
                Some(Is::Space) | None => i = step(self, k),
                Some(Is::Break) => return Edge::Break,
                Some(Is::Stop) => return Edge::Stop,
                Some(Is::Pause) => return Edge::Pause,
                Some(Is::Word) => return Edge::Word(k),
                Some(Is::Other) => return Edge::Other,
            }
        }
        Edge::End
    }

    pub fn left(&self, i: usize) -> Edge {
        self.edge(self.prev(i), Self::prev)
    }

    pub fn right(&self, i: usize) -> Edge {
        self.edge(self.next(i), Self::next)
    }

    /// True when the word at `i` begins a sentence.
    pub fn opens(&self, i: usize) -> bool {
        match self.left(i) {
            Edge::End | Edge::Break => true,
            Edge::Pause | Edge::Word(_) => false,
            Edge::Stop => {
                let before = (0..i).rev().find(|&k| self.is_word(k));
                !before.is_some_and(|w| SHORT_FORMS.contains(&self.word(w).as_str()))
            }
            // An opening quote or bracket touches its word; what matters is what comes before.
            Edge::Other => self.prev(i).is_some_and(|k| {
                self.is(k) == Some(Is::Other)
                    && self.at(k).chars().all(|c| OPENING.contains(&c))
                    && self.opens(k)
            }),
        }
    }

    /// Starts a change. Everything done under the same number is one change.
    pub fn begin(&mut self, reason: ChangeReason) -> u32 {
        self.reasons.push(reason);
        self.reasons.len() as u32
    }

    /// A piece that was changed before keeps its first reason.
    pub fn write(&mut self, i: usize, text: impl Into<String>, edit: u32) {
        let piece = &mut self.pieces[i];
        piece.now = Some(text.into());
        if piece.edit == 0 {
            piece.edit = edit;
        }
    }

    pub fn erase(&mut self, i: usize, edit: u32) {
        if !self.at(i).is_empty() {
            self.write(i, "", edit);
        }
    }

    /// Takes out pieces of the given kinds next to `i`, as far as they reach without a gap.
    pub fn erase_left(&mut self, i: usize, kinds: &[Is], edit: u32) {
        while let Some(k) = self.prev(i).filter(|&k| self.is(k).is_some_and(|is| kinds.contains(&is))) {
            self.erase(k, edit);
        }
    }

    pub fn erase_right(&mut self, i: usize, kinds: &[Is], edit: u32) {
        while let Some(k) = self.next(i).filter(|&k| self.is(k).is_some_and(|is| kinds.contains(&is))) {
            self.erase(k, edit);
        }
    }

    pub fn raise(&mut self, i: usize, edit: u32) {
        if starts_lower(self.at(i)) {
            let text = capitalised(self.at(i));
            self.write(i, text, edit);
        }
    }

    pub fn lower(&mut self, i: usize, edit: u32) {
        let text = lowered_first(self.at(i));
        self.write(i, text, edit);
    }

    /// Takes out the words from `from` to `to` with the signs that were only there for them, and
    /// hands a lost capital to the word that now begins the sentence.
    pub fn take_out(&mut self, from: usize, to: usize, reason: ChangeReason) -> u32 {
        let edit = self.begin(reason);
        let (opens, capital) = (self.opens(from), starts_upper(self.at(from)));
        let (left, right) = (self.left(from), self.right(to));
        let listing = left == Edge::Pause && self.in_a_list(from);
        for i in from..=to {
            self.erase(i, edit);
        }
        if opens {
            self.erase_right(to, &[Is::Pause, Is::Stop], edit);
            self.erase_right(to, &[Is::Space], edit);
            match self.next(to) {
                None => self.erase_left(from, &[Is::Space], edit),
                Some(next) if capital && self.is_word(next) => self.raise(next, edit),
                Some(_) => {}
            }
            return edit;
        }
        match right {
            Edge::Word(_) | Edge::Other => self.erase_right(to, &[Is::Space], edit),
            Edge::Pause => {
                self.erase_left(from, &[Is::Space], edit);
                self.erase_right(to, &[Is::Pause], edit);
                if left == Edge::Pause && !listing {
                    self.erase_left(from, &[Is::Pause], edit);
                }
            }
            Edge::End | Edge::Break | Edge::Stop => {
                self.erase_left(from, &[Is::Space], edit);
                self.erase_left(from, &[Is::Pause], edit);
            }
        }
        edit
    }

    /// "apples, um, pears": another comma shortly before means this one separates a list.
    fn in_a_list(&self, i: usize) -> bool {
        let mut words = 0;
        let mut pauses = 0;
        for k in (0..i).rev() {
            match self.is(k) {
                Some(Is::Stop | Is::Break) => return false,
                Some(Is::Pause) => pauses += 1,
                Some(Is::Word) => words += 1,
                _ => {}
            }
            if pauses == 2 || words > 5 {
                break;
            }
        }
        pauses == 2
    }

    /// The text with its marks and changes.
    pub fn finish(&self) -> (String, Vec<Mark>, Vec<Change>) {
        let mut runs: Vec<Run> = Vec::new();
        let mut i = 0;
        while i < self.len() {
            let edit = self.edit(i);
            let end = (i..self.len()).find(|&k| self.edit(k) != edit).unwrap_or(self.len());
            let heard: String = self.pieces[i..end].iter().map(|p| p.heard.as_str()).collect();
            if edit == 0 {
                runs.push(Run::same(heard));
            } else {
                runs.push(Run { kind: MarkKind::Removed, text: heard, edit });
                runs.push(Run { kind: MarkKind::Added, text: (i..end).map(|k| self.at(k)).collect(), edit });
            }
            i = end;
        }
        let (marks, changes) = settle(runs, &self.reasons);
        (self.text(), marks, changes)
    }

    /// A piece that ended up as it was heard is no change.
    fn edit(&self, i: usize) -> u32 {
        let piece = &self.pieces[i];
        if piece.now.as_deref().is_none_or(|now| now == piece.heard) {
            0
        } else {
            piece.edit
        }
    }
}
