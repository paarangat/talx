//! How loud it is, the way ears judge it.

/// 50 ms at 16 kHz: twenty levels a second.
const WINDOW: usize = 800;
/// A quiet room sits around the floor, somebody speaking loudly close to the microphone at the top.
const FLOOR_DB: f32 = -60.0;
const TOP_DB: f32 = -10.0;

/// One byte per 50 ms.
pub fn levels_of(samples: &[f32]) -> Vec<u8> {
    samples.chunks(WINDOW).map(|window| level(energy(window), window.len())).collect()
}

/// The same levels, for sound that arrives bit by bit.
#[derive(Default)]
pub(super) struct Levels {
    energy: f32,
    count: usize,
}

impl Levels {
    pub fn push(&mut self, mut samples: &[f32], mut on_level: impl FnMut(u8)) {
        while !samples.is_empty() {
            let (now, rest) = samples.split_at(samples.len().min(WINDOW - self.count));
            self.energy += energy(now);
            self.count += now.len();
            samples = rest;
            if self.count == WINDOW {
                on_level(level(self.energy, WINDOW));
                *self = Self::default();
            }
        }
    }
}

fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|sample| sample * sample).sum()
}

fn level(energy: f32, count: usize) -> u8 {
    let db = 10.0 * (energy / count as f32).max(1e-12).log10();
    // `as` saturates, and turns a NaN from a broken driver into 0.
    ((db - FLOOR_DB) / (TOP_DB - FLOOR_DB) * 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_rise_with_loudness_and_agree_with_the_live_ones() {
        let tone = |volume: f32| (0..8000).map(move |i| volume * (i as f32 * 0.17).sin()).collect::<Vec<_>>();
        let [silence, whisper, speech, shout] =
            [0.0, 0.004, 0.08, 1.0].map(|volume| levels_of(&tone(volume))[3]);
        assert_eq!(silence, 0);
        assert!(whisper > 20 && speech > whisper + 60 && shout == 255, "{whisper} {speech} {shout}");

        let sound = tone(0.08);
        let mut live = Vec::new();
        let mut levels = Levels::default();
        sound.chunks(480).for_each(|chunk| levels.push(chunk, |level| live.push(level)));
        assert_eq!(live.len(), 10);
        for (live, whole) in live.iter().zip(levels_of(&sound)) {
            assert!(live.abs_diff(whole) <= 1);
        }
    }
}
