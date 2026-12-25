//! Any sample rate to 16 kHz.
// Adapted from Handy (https://github.com/cjpais/Handy), MIT, Copyright (c) 2025 CJ Pais.

use crate::RATE;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};

const STEP_FRAMES: usize = 1024;

type Result<T> = std::result::Result<T, anyhow::Error>;

/// Takes mono sound bit by bit, so a long file is never held twice.
pub(super) struct To16k {
    rate: u32,
    taken: usize,
    /// `None` when there is nothing to convert.
    stage: Option<Stage>,
    output: Vec<f32>,
}

struct Stage {
    resampler: Fft<f32>,
    /// Less than one step, plus the latest push.
    pending: Vec<f32>,
    scratch: Vec<f32>,
    /// The resampler starts with this much silence of its own; it is dropped.
    delay_left: usize,
}

impl To16k {
    pub fn new(rate: u32) -> Result<Self> {
        let stage = if rate == RATE {
            None
        } else {
            let resampler = Fft::<f32>::new(rate as usize, RATE as usize, STEP_FRAMES, 1, FixedSync::Input)?;
            Some(Stage {
                pending: Vec::with_capacity(2 * resampler.input_frames_max()),
                scratch: vec![0.0; resampler.output_frames_max()],
                delay_left: resampler.output_delay(),
                resampler,
            })
        };
        Ok(Self { rate, taken: 0, stage, output: Vec::new() })
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn push(&mut self, samples: impl Iterator<Item = f32>) -> Result<()> {
        let Some(stage) = self.stage.as_mut() else {
            self.output.extend(samples);
            return Ok(());
        };
        let before = stage.pending.len();
        stage.pending.extend(samples);
        self.taken += stage.pending.len() - before;
        let mut used = 0;
        while stage.pending.len() - used >= stage.resampler.input_frames_next() {
            used += stage.step(used, None, &mut self.output)?;
        }
        stage.pending.drain(..used);
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<f32>> {
        let Some(mut stage) = self.stage.take() else {
            return Ok(self.output);
        };
        let expected = (stage.resampler.resample_ratio() * self.taken as f64).ceil() as usize;
        let left = stage.pending.len();
        if left > 0 {
            stage.step(0, Some(left), &mut self.output)?;
        }
        // The end is still inside the resampler; silence pushes it out.
        while self.output.len() < expected {
            stage.step(0, Some(0), &mut self.output)?;
        }
        self.output.truncate(expected);
        Ok(self.output)
    }
}

impl Stage {
    /// Converts one step of `pending` from `offset`, or only `partial` frames of it followed by
    /// silence. Returns how many frames it used.
    fn step(&mut self, offset: usize, partial: Option<usize>, output: &mut Vec<f32>) -> Result<usize> {
        let input = InterleavedSlice::new(&self.pending[..], 1, self.pending.len())?;
        let room = self.scratch.len();
        let mut converted = InterleavedSlice::new_mut(&mut self.scratch[..], 1, room)?;
        let mut indexing = Indexing::new().input_offset(offset);
        indexing.partial_len = partial;
        let (used, produced) = self.resampler.process_into_buffer(&input, &mut converted, Some(&indexing))?;
        let dropped = self.delay_left.min(produced);
        self.delay_left -= dropped;
        output.extend_from_slice(&self.scratch[dropped..produced]);
        Ok(used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_length_and_pitch() {
        for rate in [8_000, 22_050, 44_100, 48_000, 96_000] {
            let tone = (0..rate).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin());
            let mut to_16k = To16k::new(rate).unwrap();
            let tone: Vec<f32> = tone.collect();
            for piece in tone.chunks(777) {
                to_16k.push(piece.iter().copied()).unwrap();
            }
            let out = to_16k.finish().unwrap();
            assert!(out.len().abs_diff(16_000) <= 1, "{rate}: {}", out.len());
            let crossings = out.windows(2).filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0).count();
            assert!(crossings.abs_diff(440) <= 1, "{rate}: {crossings} Hz");
            // In step with the original, not merely the same pitch: less than half a sample of
            // delay is left, which is 0.09 at the steepest place of this tone.
            let error = out[2000..14_000].iter().enumerate().map(|(i, sample)| {
                let expected = ((i + 2000) as f32 * 440.0 * std::f32::consts::TAU / 16_000.0).sin();
                (sample - expected).abs()
            });
            let error = error.fold(0.0, f32::max);
            assert!(error < 0.09, "{rate}: {error}");
        }
    }
}
