//! The marked-up view: what changed between the words heard and the text written.
//!
//! Two promises hold for every list of marks Talx makes. Joining all runs that are not
//! `Removed` gives the written text; joining all runs that are not `Added` gives the words
//! heard. Both exactly, spaces included.
//!
//! Blanks that were merely tidied (a space at the start, a doubled space) are marked but belong
//! to no change, because a line saying "nothing became nothing" helps nobody.

use crate::diff;
use crate::language;
use crate::text::{fold, kind_of, pieces, words, Kind};
use crate::{Change, ChangeReason, Mark, MarkKind};
use std::collections::HashMap;
use unicode_segmentation::UnicodeSegmentation;

/// How many examples one line of "what changed" shows.
const EXAMPLES: usize = 5;

/// Word-level comparison. Neighbouring removals and additions become one change.
pub fn compare(heard: &str, written: &str) -> (Vec<Mark>, Vec<Change>) {
    compare_knowing(heard, written, &[])
}

/// Like [`compare`], for a text that went through the rules first: what they did by name (your
/// dictionary, your snippets, your commands) keeps its reason.
pub fn compare_knowing(heard: &str, written: &str, known: &[Change]) -> (Vec<Mark>, Vec<Change>) {
    let by_name: Vec<&Change> = known
        .iter()
        .filter(|c| {
            matches!(c.reason, ChangeReason::Dictionary | ChangeReason::Snippet | ChangeReason::Command)
        })
        .collect();
    let old: Vec<&str> = pieces(heard).map(|p| p.0).collect();
    let new: Vec<&str> = pieces(written).map(|p| p.0).collect();
    let mut runs = Vec::new();
    let mut edits = Vec::new();
    let mut at = 0;
    for (a, b) in diff::regions(&old, &new) {
        runs.push(Run::same(old[at..a.start].concat()));
        let (before, after) = (old[a.clone()].concat(), new[b].concat());
        let same = |c: &&&Change| {
            !c.before.is_empty()
                && fold(&before).contains(&fold(&c.before))
                && (c.after == "↵" && after.contains('\n') || after.contains(&c.after))
        };
        let reason = by_name.iter().find(same).map(|c| c.reason);
        let previous = words(&old[a.start.saturating_sub(4)..a.start].concat());
        edits.push(reason.unwrap_or_else(|| reason_for(&before, &after, previous.last())));
        let edit = edits.len() as u32;
        runs.push(Run { kind: MarkKind::Removed, text: before, edit });
        runs.push(Run { kind: MarkKind::Added, text: after, edit });
        at = a.end;
    }
    runs.push(Run::same(old[at..].concat()));
    settle(runs, &edits)
}

/// The final text of a marked-up run, spaces included.
pub fn text_of(marks: &[Mark]) -> String {
    marks.iter().filter(|m| m.kind != MarkKind::Removed).map(|m| m.text.as_str()).collect()
}

/// The words as they were heard.
pub fn heard_of(marks: &[Mark]) -> String {
    marks.iter().filter(|m| m.kind != MarkKind::Added).map(|m| m.text.as_str()).collect()
}

/// Undoes one change and returns the new text, marks and remaining changes.
pub fn put_back(marks: &[Mark], changes: &[Change], change_id: u32) -> (String, Vec<Mark>, Vec<Change>) {
    let mut out: Vec<Mark> = Vec::with_capacity(marks.len());
    for m in marks {
        if m.change != Some(change_id) {
            push(&mut out, m.clone());
        } else if m.kind == MarkKind::Removed {
            push(&mut out, Mark { kind: MarkKind::Same, text: m.text.clone(), change: None });
        }
    }
    let left = changes.iter().filter(|c| c.id != change_id).cloned().collect();
    (text_of(&out), out, left)
}

/// When a hand edit swapped one short phrase for another, returns (what was there, what is
/// there now): a word worth teaching. Numbers and everyday words are not.
pub fn one_swap(before: &str, after: &str) -> Option<(String, String)> {
    let (_, changes) = compare(before, after);
    let [change] = changes.as_slice() else { return None };
    let (old, new) = (words(&change.before), words(&change.after));
    let short = |w: &[String]| (1..=3).contains(&w.len());
    let everyday = new.iter().all(|w| language::is_common(w)) && change.after == change.after.to_lowercase();
    let has_digit = change.after.chars().any(|c| c.is_ascii_digit());
    (change.count == 1 && short(&old) && short(&new) && !everyday && !has_digit)
        .then(|| (change.before.clone(), change.after.clone()))
}

/// One run before changes are numbered. `edit` is 1-based; 0 belongs to no change.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub kind: MarkKind,
    pub text: String,
    pub edit: u32,
}

impl Run {
    pub fn same(text: String) -> Self {
        Run { kind: MarkKind::Same, text, edit: 0 }
    }
}

/// Turns single edits into the marks and the grouped lines people read. `reasons[edit - 1]` is
/// why an edit was made. All fillers share one line, as do repeats and capitals; anything else
/// is grouped only when the same words became the same words.
pub(crate) fn settle(runs: Vec<Run>, reasons: &[ChangeReason]) -> (Vec<Mark>, Vec<Change>) {
    let mut texts = vec![(String::new(), String::new()); reasons.len()];
    for run in runs.iter().filter(|r| r.edit > 0) {
        let (before, after) = &mut texts[run.edit as usize - 1];
        match run.kind {
            MarkKind::Removed => before.push_str(&run.text),
            MarkKind::Added => after.push_str(&run.text),
            MarkKind::Same => {}
        }
    }

    let mut changes: Vec<Change> = Vec::new();
    let mut examples: Vec<Vec<(String, String)>> = Vec::new();
    let mut lines: HashMap<(ChangeReason, String, String), u32> = HashMap::new();
    let mut line_of = vec![None; reasons.len()];
    for run in runs.iter().filter(|r| r.edit > 0 && !r.text.is_empty()) {
        let edit = run.edit as usize - 1;
        let (before, after) = &texts[edit];
        let blank = |s: &str| s.chars().all(|c| c.is_whitespace() && c != '\n');
        if line_of[edit].is_some() || (blank(before) && blank(after)) {
            continue;
        }
        let reason = reasons[edit];
        let (before, after) = example(reason, before, after);
        let shared = matches!(reason, ChangeReason::Filler | ChangeReason::Repeat | ChangeReason::Capitals);
        let key = if shared {
            (reason, String::new(), String::new())
        } else {
            (reason, fold(&before), fold(&after))
        };
        let line = *lines.entry(key).or_insert_with(|| {
            let id = changes.len() as u32 + 1;
            changes.push(Change { id, reason, before: String::new(), after: String::new(), count: 0 });
            examples.push(Vec::new());
            id
        });
        line_of[edit] = Some(line);
        changes[line as usize - 1].count += 1;
        let seen = &mut examples[line as usize - 1];
        if seen.len() < EXAMPLES && !seen.iter().any(|(b, _)| fold(b) == fold(&before)) {
            seen.push((before, after));
        }
    }
    for (change, seen) in changes.iter_mut().zip(&examples) {
        let list = |f: fn(&(String, String)) -> &str| {
            let some: Vec<&str> = seen.iter().map(f).filter(|s| !s.is_empty()).collect();
            some.join(", ")
        };
        change.before = list(|e| &e.0);
        change.after = list(|e| &e.1);
    }

    let mut marks = Vec::with_capacity(runs.len());
    for run in runs {
        let change = if run.edit == 0 { None } else { line_of[run.edit as usize - 1] };
        push(&mut marks, Mark { kind: run.kind, text: run.text, change });
    }
    (marks, changes)
}

fn push(out: &mut Vec<Mark>, mark: Mark) {
    if mark.text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if last.kind == mark.kind && last.change == mark.change => last.text.push_str(&mark.text),
        _ => out.push(mark),
    }
}

/// What one edit looks like in the list: without the blanks and commas that went with it.
fn example(reason: ChangeReason, before: &str, after: &str) -> (String, String) {
    let bare = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || ",;….".contains(c)).to_string();
    let written = |s: &str| {
        if s.contains('\n') && s.trim().is_empty() {
            "↵".to_string()
        } else {
            s.trim().to_string()
        }
    };
    match reason {
        // "Um, let's" → "Let's" is about "Um"; the capital only moved along.
        ChangeReason::Filler => {
            let left = without_shared_end(before, after).0;
            (left.trim_matches(|c: char| !c.is_alphanumeric()).to_string(), String::new())
        }
        ChangeReason::Command => {
            let (before, after) = without_shared_end(before, after);
            (bare(before), written(after))
        }
        ChangeReason::Repeat if after.trim().is_empty() && !before.trim().ends_with(['-', '–', '—']) => {
            let said = bare(before);
            let all = words(&said);
            let unit = (1..=all.len()).find(|n| all.chunks(*n).all(|c| c == &all[..*n])).unwrap_or(all.len());
            let once = pieces(&said)
                .scan(0, |n, (p, k)| {
                    *n += usize::from(k == Kind::Word);
                    (*n < unit || (*n == unit && k == Kind::Word)).then_some(p)
                })
                .collect::<String>();
            (format!("{once} {said}"), once)
        }
        ChangeReason::Repeat => (bare(before), written(after)),
        _ => (before.trim().to_string(), written(after)),
    }
}

/// Cuts the last word off both when it is the same one.
fn without_shared_end<'a>(before: &'a str, after: &'a str) -> (&'a str, &'a str) {
    let last = |s: &'a str| s.split_word_bound_indices().rfind(|(_, p)| kind_of(p) == Kind::Word);
    match (last(before), last(after)) {
        (Some((i, a)), Some((k, b))) if fold(a) == fold(b) => (&before[..i], &after[..k]),
        _ => (before, after),
    }
}

/// Words people say when they change their mind, seen in what was removed.
pub(crate) const SECOND_THOUGHTS: &[&str] = &[
    "no",
    "sorry",
    "actually",
    "rather",
    "wait",
    "mean",
    "scratch",
    "correction",
    "instead",
    "nein",
    "perdón",
    "pardon",
    "non",
    "nee",
];

/// Guesses why a writing model made a change. `previous` is the word before it.
pub(crate) fn reason_for(before: &str, after: &str, previous: Option<&String>) -> ChangeReason {
    let (old, new) = (words(before), words(after));
    let digits = |s: &str| s.chars().any(char::is_numeric);
    if old == new {
        return ChangeReason::Capitals;
    }
    if new.is_empty() {
        if !old.is_empty() && old.iter().all(|w| language::is_hesitation(w)) {
            return ChangeReason::Filler;
        }
        if old.len() == 1 && old.first() == previous {
            return ChangeReason::Repeat;
        }
    }
    if old.iter().any(|w| SECOND_THOUGHTS.contains(&w.as_str())) && old.len() > new.len() {
        return ChangeReason::Correction;
    }
    if digits(after) != digits(before) {
        return ChangeReason::Number;
    }
    ChangeReason::Wording
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds(heard: &str, written: &str) {
        let (marks, changes) = compare(heard, written);
        assert_eq!(text_of(&marks), written, "{heard:?} → {written:?}");
        assert_eq!(heard_of(&marks), heard, "{heard:?} → {written:?}");
        // Undoing everything, in either order, gives the words heard back, blanks aside.
        for reverse in [false, true] {
            let mut ids: Vec<u32> = changes.iter().map(|c| c.id).collect();
            if reverse {
                ids.reverse();
            }
            let (mut m, mut c) = (marks.clone(), changes.clone());
            for id in ids {
                let (text, next, left) = put_back(&m, &c, id);
                assert_eq!(text, text_of(&next));
                assert_eq!(heard_of(&next), heard);
                (m, c) = (next, left);
            }
            assert!(c.is_empty());
            let squeeze = |s: &str| s.split_whitespace().collect::<String>();
            assert_eq!(squeeze(&text_of(&m)), squeeze(heard));
        }
    }

    /// xorshift: enough randomness for made-up sentences, the same on every run.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, sides: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % sides as u64) as usize
        }
    }

    #[test]
    fn made_up_texts_round_trip() {
        const BITS: &[&str] = &[
            "the",
            "The",
            " ",
            " ",
            " ",
            "  ",
            "um",
            ", ",
            ". ",
            "नमस्ते",
            "世界",
            "你好",
            "👩‍👩‍👧",
            "e\u{301}",
            "\n",
            "\n\n",
            "مرحبا",
            "12%",
            "don't",
            "-",
            "a@b.co",
            "…",
            "I",
        ];
        let mut dice = Dice(0x7A1C_0001);
        for _ in 0..3_000 {
            let heard: Vec<&str> = (0..dice.roll(24)).map(|_| BITS[dice.roll(BITS.len())]).collect();
            let mut written = heard.clone();
            for _ in 0..dice.roll(6) {
                let at = dice.roll(written.len() + 1);
                match dice.roll(3) {
                    0 if at < written.len() => drop(written.remove(at)),
                    1 if at < written.len() => written[at] = BITS[dice.roll(BITS.len())],
                    _ => written.insert(at, BITS[dice.roll(BITS.len())]),
                }
            }
            holds(&heard.concat(), &written.concat());
        }
    }

    #[test]
    fn long_and_unlike_texts_round_trip() {
        let mut dice = Dice(99);
        let text =
            |dice: &mut Dice, n: usize| (0..n).map(|_| format!("w{} ", dice.roll(3000))).collect::<String>();
        let (a, b) = (text(&mut dice, 2500), text(&mut dice, 2500));
        holds(&a, &b);
        holds("", "x");
        holds("x", "");
        holds("", "");
    }

    #[test]
    fn neighbours_become_one_readable_change() {
        let (marks, changes) =
            compare("can you ask daniel no sorry ilya to call", "can you ask Ilya to call");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].reason, ChangeReason::Correction);
        assert_eq!((changes[0].before.as_str(), changes[0].after.as_str()), ("daniel no sorry ilya", "Ilya"));
        assert_eq!(marks.len(), 4);
    }

    #[test]
    fn says_why() {
        for (heard, written, reason) in [
            ("we are um done", "we are done", ChangeReason::Filler),
            ("in the the box", "in the box", ChangeReason::Repeat),
            ("hello there", "Hello there", ChangeReason::Capitals),
            ("twelve percent", "12%", ChangeReason::Number),
            ("he go home", "he goes home", ChangeReason::Wording),
        ] {
            let (_, changes) = compare(heard, written);
            assert_eq!(changes.len(), 1, "{heard}");
            assert_eq!(changes[0].reason, reason, "{heard}");
        }
    }

    #[test]
    fn only_a_real_name_or_term_is_worth_teaching() {
        let swap = |a, b| one_swap(a, b).map(|(x, y)| format!("{x}>{y}"));
        assert_eq!(swap("ask pria today", "ask Priya today").as_deref(), Some("pria>Priya"));
        assert_eq!(swap("run cube control now", "run kubectl now").as_deref(), Some("cube control>kubectl"));
        assert_eq!(swap("we go home", "we went home"), None);
        assert_eq!(swap("at 5 today", "at 6 today"), None);
        assert_eq!(swap("ask pria to go to rome", "ask Priya to fly to Paris"), None);
    }
}
