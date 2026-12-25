//! Finds which runs of pieces differ between two texts.

use std::collections::HashMap;
use std::ops::Range;

/// A stretch of `old` that was replaced by a stretch of `new`. Either may be empty.
pub type Region = (Range<usize>, Range<usize>);

/// Above this many comparisons the exact method gets too slow and unique words are used as
/// anchors to cut the problem up first.
const EXACT_LIMIT: usize = 400_000;

pub fn regions(old: &[&str], new: &[&str]) -> Vec<Region> {
    let mut same = Vec::new();
    match_up(old, new, 0, 0, &mut same);
    let mut out: Vec<Region> = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (a, b) in same.into_iter().chain([(old.len(), new.len())]) {
        if a > i || b > j {
            push(&mut out, old, (i..a, j..b));
        }
        (i, j) = (a + 1, b + 1);
    }
    out
}

/// A lone space between two changes is part of one change: "daniel no" → "Ilya" reads better
/// than two separate marks around a blank.
fn push(out: &mut Vec<Region>, old: &[&str], next: Region) {
    if let Some(last) = out.last_mut() {
        let between = &old[last.0.end..next.0.start];
        if !between.is_empty() && between.iter().all(|p| p.trim().is_empty() && !p.contains('\n')) {
            last.0.end = next.0.end;
            last.1.end = next.1.end;
            return;
        }
    }
    out.push(next);
}

/// Appends the pairs of equal pieces, in order.
fn match_up(old: &[&str], new: &[&str], at_old: usize, at_new: usize, out: &mut Vec<(usize, usize)>) {
    let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    out.extend((0..head).map(|k| (at_old + k, at_new + k)));
    let (old, new) = (&old[head..], &new[head..]);
    let (at_old, at_new) = (at_old + head, at_new + head);
    let tail = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    let (old_mid, new_mid) = (&old[..old.len() - tail], &new[..new.len() - tail]);

    if !old_mid.is_empty() && !new_mid.is_empty() {
        if old_mid.len() * new_mid.len() <= EXACT_LIMIT {
            longest_common(old_mid, new_mid, at_old, at_new, out);
        } else {
            let mut from = (0, 0);
            // Without a single shared unique word there is nothing to line up: one big change.
            let anchors = anchors(old_mid, new_mid);
            if !anchors.is_empty() {
                for (a, b) in anchors {
                    match_up(&old_mid[from.0..a], &new_mid[from.1..b], at_old + from.0, at_new + from.1, out);
                    out.push((at_old + a, at_new + b));
                    from = (a + 1, b + 1);
                }
                match_up(&old_mid[from.0..], &new_mid[from.1..], at_old + from.0, at_new + from.1, out);
            }
        }
    }
    let (a, b) = (at_old + old_mid.len(), at_new + new_mid.len());
    out.extend((0..tail).map(|k| (a + k, b + k)));
}

fn longest_common(old: &[&str], new: &[&str], at_old: usize, at_new: usize, out: &mut Vec<(usize, usize)>) {
    let width = new.len() + 1;
    // Words weigh more than blanks and signs, so a shared word always beats shared spaces.
    let weight = |p: &str| if p.chars().any(char::is_alphanumeric) { 8 } else { 1u32 };
    let mut best = vec![0u32; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            best[i * width + j] = if old[i] == new[j] {
                weight(old[i]) + best[(i + 1) * width + j + 1]
            } else {
                best[(i + 1) * width + j].max(best[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            out.push((at_old + i, at_new + j));
            i += 1;
            j += 1;
        } else if best[(i + 1) * width + j] >= best[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
}

/// Pieces that occur exactly once on both sides, in an order both sides agree on.
fn anchors(old: &[&str], new: &[&str]) -> Vec<(usize, usize)> {
    fn once<'a>(side: &[&'a str]) -> HashMap<&'a str, Option<usize>> {
        let mut seen = HashMap::new();
        for (i, p) in side.iter().enumerate() {
            seen.entry(*p).and_modify(|e| *e = None).or_insert(Some(i));
        }
        seen
    }
    let in_new = once(new);
    let mut pairs: Vec<(usize, usize)> = once(old)
        .into_iter()
        .filter_map(|(p, a)| Some((a?, in_new.get(p).copied().flatten()?)))
        .collect();
    pairs.sort_unstable();

    // Longest increasing run of positions in `new`.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![usize::MAX; pairs.len()];
    for k in 0..pairs.len() {
        let slot = ends.partition_point(|&e| pairs[e].1 < pairs[k].1);
        if slot > 0 {
            before[k] = ends[slot - 1];
        }
        if slot == ends.len() {
            ends.push(k);
        } else {
            ends[slot] = k;
        }
    }
    let mut chain = Vec::with_capacity(ends.len());
    let mut at = ends.last().copied().unwrap_or(usize::MAX);
    while at != usize::MAX {
        chain.push(pairs[at]);
        at = before[at];
    }
    chain.reverse();
    chain
}
