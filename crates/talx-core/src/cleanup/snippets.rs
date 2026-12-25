//! Snippets: say a little, write a lot.

use super::line::{Edge, Is, Line};
use super::{Cleaned, Context};
use crate::language::is_common;
use crate::text::words;
use crate::{ChangeReason, Snippet};

/// "Write to me at my email": after these the short name stands for the long text.
const LEADS_IN: &[&str] = &[
    "at", "to", "is", "it's", "here's", "insert", "snippet", "via", "on", "with", "under", "use", "visit",
    "bei", "an", "unter", "ist", "à", "a", "en", "es", "est", "è", "hai", "par",
];

pub fn apply(line: &mut Line, cx: &Context, out: &mut Cleaned) {
    // The longest first: "my work email" before "work email".
    let mut snippets: Vec<(Vec<String>, &Snippet)> =
        cx.snippets.iter().map(|s| (words(&s.say), s)).filter(|(say, _)| !say.is_empty()).collect();
    snippets.sort_by_key(|(say, _)| std::cmp::Reverse(say.len()));

    let mut done = 0;
    for i in line.words() {
        if i < done || !line.is_word(i) {
            continue;
        }
        let Some((last, snippet, unusual)) = snippets.iter().find_map(|(say, snippet)| {
            let last = line.says(i, say)?;
            let unusual = say.iter().any(|w| !is_common(w)) && say.concat().chars().count() >= 3;
            Some((last, *snippet, unusual))
        }) else {
            continue;
        };
        let (left, right) = (line.left(i), line.right(last));
        let leads_in = matches!(left, Edge::Word(w) if LEADS_IN.contains(&line.word(w).as_str()));
        // "My email is broken" talks about it; "my email" and "reach me at my email" want it.
        if !(unusual || right.is_gap() && (left.is_gap() || leads_in)) {
            continue;
        }
        let alone = line.words().iter().all(|w| (i..=last).contains(w));
        let edit = line.begin(ChangeReason::Snippet);
        let text = fill_in(&snippet.write, cx.clipboard);
        for k in i..=last {
            line.erase(k, edit);
        }
        // A greeting over two lines ends the way it was written, not with a full stop.
        let closed = text.contains('\n') || text.ends_with(['.', '!', '?', ',', ':']);
        line.write(i, text, edit);
        if alone {
            (0..line.len()).filter(|&k| k != i).for_each(|k| line.erase(k, edit));
        } else if closed {
            line.erase_right(last, &[Is::Stop, Is::Pause], edit);
        }
        out.used_snippets.push(snippet.id.clone());
        done = last + 1;
    }
}

fn fill_in(text: &str, clipboard: Option<&str>) -> String {
    let now = chrono::Local::now();
    // In one pass, so a copied "{date}" stays what it is.
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(tail) = rest.strip_prefix("{date}") {
            out.push_str(&now.format("%-d %B %Y").to_string());
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("{time}") {
            out.push_str(&now.format("%H:%M").to_string());
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("{clipboard}") {
            out.push_str(clipboard.unwrap_or_default());
            rest = tail;
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out + rest
}
