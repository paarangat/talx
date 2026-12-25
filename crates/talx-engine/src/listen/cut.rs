//! Decides where a recording can be cut, so that every segment can be heard on its own, and
//! leaves out everything where nobody speaks.

use crate::vad::{Detector, Gate, FRAME};
use crate::RATE;
use std::collections::VecDeque;
use std::sync::Arc;
use talx_core::Place;

const fn frames(ms: usize) -> usize {
    ms * RATE as usize / 1000 / FRAME
}

/// Kept around speech, so soft first and last sounds ("f", "h") stay whole.
const LEAD: usize = frames(320);
const TAIL: usize = frames(256);
/// Without any pause, the cut goes to the quietest place in this last stretch.
const SEARCH: usize = frames(8_000);
/// About the length of a gap between two words.
const GAP: usize = 5;

pub(super) struct Rules {
    /// (from this length, this much of a pause is enough), in frames. The longer a segment, the
    /// shorter the pause: context helps the engine, but the segment has to end somewhere.
    pauses: &'static [(usize, usize)],
    longest: usize,
}

impl Rules {
    /// Speech models take about 30 seconds at a time.
    pub const DEVICE: Self = Self {
        pauses: &[
            (0, frames(4_000)),
            (frames(10_000), frames(1_000)),
            (frames(16_000), frames(500)),
            (frames(20_000), frames(250)),
        ],
        longest: frames(25_000),
    };
    /// Providers take long recordings and charge a minimum per request, so fewer and longer ones.
    pub const CLOUD: Self = Self {
        pauses: &[
            (0, frames(15_000)),
            (frames(30_000), frames(4_000)),
            (frames(120_000), frames(1_000)),
            (frames(240_000), frames(300)),
        ],
        longest: frames(300_000),
    };

    pub fn of(place: Place) -> &'static Self {
        match place {
            Place::Device => &Self::DEVICE,
            Place::Cloud => &Self::CLOUD,
        }
    }
}

/// A stretch with speech, in samples from the start of the recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cut {
    pub start: usize,
    pub end: usize,
    /// How much of it is speech.
    pub speech: usize,
}

#[derive(Clone)]
pub(super) struct Segment {
    pub cut: Cut,
    pub samples: Arc<Vec<f32>>,
}

/// Works in frames; knows nothing about the sound itself.
struct Cutter {
    rules: &'static Rules,
    gate: Gate,
    /// Frames judged so far.
    now: usize,
    /// How likely the last frames are speech.
    likely: VecDeque<f32>,
    /// Everything before belongs to earlier segments.
    floor: usize,
    /// Start and speech of the segment being spoken.
    open: Option<(usize, usize)>,
    spoken_until: usize,
}

impl Cutter {
    fn new(rules: &'static Rules) -> Self {
        Self {
            rules,
            gate: Gate::default(),
            now: 0,
            likely: VecDeque::new(),
            floor: 0,
            open: None,
            spoken_until: 0,
        }
    }

    fn push(&mut self, likely: f32) -> Option<Cut> {
        if self.likely.len() == SEARCH {
            self.likely.pop_front();
        }
        self.likely.push_back(likely);
        self.now += 1;
        if self.gate.push(likely) {
            let start = self.now.saturating_sub(1 + Gate::DELAY + LEAD).max(self.floor);
            self.open.get_or_insert((start, Gate::DELAY)).1 += 1;
            self.spoken_until = self.now;
        }
        let length = self.now - self.open?.0;
        let pause = self.now - self.spoken_until;
        if self.rules.pauses.iter().any(|&(from, enough)| length >= from && pause >= enough) {
            self.close()
        } else if length >= self.rules.longest {
            self.close_at(self.quietest())
        } else {
            None
        }
    }

    /// Ends the segment after its last word.
    fn close(&mut self) -> Option<Cut> {
        self.close_at(self.end())
    }

    fn close_at(&mut self, end: usize) -> Option<Cut> {
        let (start, speech) = self.open.take()?;
        self.floor = end;
        if self.spoken_until > end {
            self.open = Some((end, self.spoken_until - end));
        }
        Some(cut(start, end, speech))
    }

    fn so_far(&self) -> Option<Cut> {
        self.open.map(|(start, speech)| cut(start, self.end(), speech))
    }

    fn end(&self) -> usize {
        (self.spoken_until + TAIL).min(self.now)
    }

    fn quietest(&self) -> usize {
        let likely: Vec<f32> = self.likely.iter().copied().collect();
        let sum = |at: &usize| likely[*at..at + GAP].iter().sum::<f32>();
        let places = (0..(likely.len() + 1).saturating_sub(GAP)).rev();
        let place = places.min_by(|a, b| sum(a).total_cmp(&sum(b))).unwrap_or(0);
        self.now - likely.len() + place + GAP / 2
    }

    /// The first frame that may still be needed.
    fn needed(&self) -> usize {
        self.open.map_or(self.now.saturating_sub(Gate::DELAY + LEAD).max(self.floor), |(start, _)| start)
    }
}

fn cut(start: usize, end: usize, speech: usize) -> Cut {
    Cut { start: start * FRAME, end: end * FRAME, speech: speech * FRAME }
}

/// Silence that makes the last frame complete.
fn filling(total: usize) -> Vec<f32> {
    vec![0.0; total.next_multiple_of(FRAME) - total]
}

/// The segments of a finished recording.
pub(super) fn plan(mut detector: Detector, samples: &[f32], rules: &'static Rules) -> Vec<Cut> {
    let mut cutter = Cutter::new(rules);
    let filling = filling(samples.len());
    let parts = samples.chunks(10 * RATE as usize).chain([&filling[..]]);
    let likely = parts.flat_map(|part| detector.push(part));
    let mut cuts: Vec<Cut> = likely.filter_map(|likely| cutter.push(likely)).collect();
    cuts.extend(cutter.close());
    if let Some(last) = cuts.last_mut() {
        last.end = last.end.min(samples.len());
    }
    cuts
}

/// The end of a running recording, as far as it is still needed.
pub(super) struct Sound {
    detector: Detector,
    cutter: Cutter,
    samples: Vec<f32>,
    /// Where `samples` begins in the recording.
    offset: usize,
}

impl Sound {
    pub fn new(detector: Detector, rules: &'static Rules) -> Self {
        Self { detector, cutter: Cutter::new(rules), samples: Vec::new(), offset: 0 }
    }

    /// Returns the segments that are complete now.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Segment> {
        self.samples.extend(samples);
        let likely = self.detector.push(samples);
        let cuts: Vec<Cut> = likely.into_iter().filter_map(|likely| self.cutter.push(likely)).collect();
        let segments = cuts.into_iter().map(|cut| self.segment(cut)).collect();
        let done = self.cutter.needed() * FRAME - self.offset;
        // Not every time, because the rest has to move.
        if done > RATE as usize {
            self.samples.drain(..done);
            self.offset += done;
        }
        segments
    }

    /// Ends the segment being spoken.
    pub fn close(&mut self) -> Option<Segment> {
        self.cutter.close().map(|cut| self.segment(cut))
    }

    /// The end of the recording: judges the last samples too.
    pub fn finish(&mut self) -> Vec<Segment> {
        let total = self.offset + self.samples.len();
        let mut segments = self.push(&filling(total));
        segments.extend(self.close());
        if let Some(last) = segments.last_mut() {
            last.cut.end = last.cut.end.min(total);
            Arc::make_mut(&mut last.samples).truncate(last.cut.end - last.cut.start);
        }
        segments
    }

    /// The segment being spoken, up to now.
    pub fn so_far(&self) -> Option<Segment> {
        self.cutter.so_far().map(|cut| self.segment(cut))
    }

    fn segment(&self, cut: Cut) -> Segment {
        Segment {
            samples: Arc::new(self.samples[cut.start - self.offset..cut.end - self.offset].to_vec()),
            cut,
        }
    }

    /// Where the last word ended; 0 when nobody has spoken yet.
    pub fn spoken_until(&self) -> usize {
        self.cutter.spoken_until * FRAME
    }

    pub fn quiet_ms(&self) -> u32 {
        ((self.cutter.now - self.cutter.spoken_until) * FRAME * 1000 / RATE as usize) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (seconds, likely) after each other.
    fn cuts(rules: &'static Rules, sound: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let mut cutter = Cutter::new(rules);
        let frames = sound
            .iter()
            .flat_map(|&(seconds, likely)| std::iter::repeat_n(likely, (seconds / 0.032).round() as usize));
        let mut found: Vec<Cut> = frames.filter_map(|likely| cutter.push(likely)).collect();
        found.extend(cutter.close());
        found.iter().map(|cut| (cut.start as f32 / RATE as f32, cut.end as f32 / RATE as f32)).collect()
    }

    fn close_to(found: &[(f32, f32)], expected: &[(f32, f32)]) {
        let near = |a: f32, b: f32| (a - b).abs() < 0.07;
        let right = found.len() == expected.len()
            && found.iter().zip(expected).all(|(a, b)| near(a.0, b.0) && near(a.1, b.1));
        assert!(right, "{found:?} instead of {expected:?}");
    }

    #[test]
    fn silence_and_clicks_are_left_out_and_words_get_some_air() {
        close_to(&cuts(&Rules::DEVICE, &[(60.0, 0.1), (0.064, 0.9), (30.0, 0.0)]), &[]);
        close_to(
            &cuts(&Rules::DEVICE, &[(3.0, 0.0), (0.5, 0.9), (0.4, 0.1), (0.5, 0.9), (2.0, 0.0)]),
            &[(2.68, 4.656)],
        );
        // From the first sample to the last.
        close_to(&cuts(&Rules::DEVICE, &[(1.0, 0.9)]), &[(0.0, 1.0)]);
    }

    #[test]
    fn the_longer_a_segment_the_shorter_the_pause_that_ends_it() {
        let talk = [
            (5.0, 0.9),
            (1.5, 0.0),
            (7.0, 0.9),
            (0.6, 0.0),
            (1.0, 0.9),
            (1.2, 0.0),
            (17.0, 0.9),
            (0.6, 0.0),
            (5.0, 0.9),
        ];
        close_to(&cuts(&Rules::DEVICE, &talk), &[(0.0, 15.356), (15.98, 33.556), (33.58, 38.9)]);
        close_to(&cuts(&Rules::CLOUD, &talk), &[(0.0, 38.9)]);
        close_to(&cuts(&Rules::DEVICE, &[(1.0, 0.9), (6.0, 0.0), (1.0, 0.9)]), &[(0.0, 1.256), (6.68, 8.0)]);
    }

    #[test]
    fn talking_without_a_pause_is_cut_between_two_words_and_loses_nothing() {
        let talk = [(20.0, 0.95), (0.16, 0.5), (12.0, 0.95)];
        close_to(&cuts(&Rules::DEVICE, &talk), &[(0.0, 20.08), (20.08, 32.16)]);
        for minutes in cuts(&Rules::DEVICE, &[(200.0, 0.9)]).windows(2) {
            assert_eq!(minutes[0].1, minutes[1].0);
        }
    }

    #[test]
    fn live_and_finished_recordings_are_cut_the_same_way() {
        let detector = || crate::vad::Vad::new(std::path::Path::new("/nowhere")).detector();
        let loud = |i: usize| (i / 40_000) % 3 != 1 || (i / 200_000) % 2 == 1;
        let samples: Vec<f32> =
            (0..1_000_123).map(|i| if loud(i) { 0.3 * (i as f32 * 0.3).sin() } else { 0.0 }).collect();
        let planned = plan(detector(), &samples, &Rules::DEVICE);
        let mut sound = Sound::new(detector(), &Rules::DEVICE);
        let mut live: Vec<Segment> = samples.chunks(1_600).flat_map(|chunk| sound.push(chunk)).collect();
        live.extend(sound.finish());
        assert!(planned.len() > 2);
        assert_eq!(live.len(), planned.len());
        for (segment, cut) in live.iter().zip(&planned) {
            assert_eq!(segment.cut, *cut);
            assert_eq!(segment.samples[..], samples[cut.start..cut.end]);
        }
    }
}
