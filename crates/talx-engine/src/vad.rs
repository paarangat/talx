//! Finds speech, so silence is never sent to an engine that would invent words for it.

use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use transcribe_cpp::{Backend, Model, ModelOptions, VadSession, VadSessionOptions};

/// Speech is judged in steps of 32 ms.
pub(crate) const FRAME: usize = 512;
/// Speech begins above the first value and ends below the second, so it does not flicker.
const BEGINS: f32 = 0.5;
const ENDS: f32 = 0.35;
/// About 100 ms. Shorter bursts are clicks and coughs; even "yes" is longer.
const SHORTEST: usize = 3;

/// The bundled voice-activity model, loaded once.
pub(crate) struct Vad {
    path: PathBuf,
    /// `None` inside means it was tried and does not work here.
    model: Mutex<Option<Option<Model>>>,
}

impl Vad {
    pub fn new(resource_dir: &Path) -> Self {
        Self { path: resource_dir.join("silero-vad.gguf"), model: Mutex::new(None) }
    }

    pub fn detector(&self) -> Detector {
        let judge = self.silero().map_or_else(|| Judge::Loudness(Loudness::default()), Judge::Silero);
        Detector { judge }
    }

    fn silero(&self) -> Option<Box<VadSession>> {
        let mut slot = self.model.lock();
        let model = slot.get_or_insert_with(|| {
            if !processor_is_supported() {
                return None;
            }
            transcribe_cpp::disable_logging();
            let options = ModelOptions { backend: Backend::Cpu, ..Default::default() };
            Model::load_with(&self.path, &options)
                .inspect_err(|error| log::warn!("speech detection falls back to loudness: {error}"))
                .ok()
        });
        model.as_ref()?.vad_session_with(&VadSessionOptions { n_threads: 1 }).ok().map(Box::new)
    }
}

/// The speech library is built for processors from 2013 on and would crash on older ones.
pub(crate) fn processor_is_supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
            && std::arch::is_x86_feature_detected!("f16c")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        true
    }
}

/// Judges sound as it comes in.
pub(crate) struct Detector {
    judge: Judge,
}

enum Judge {
    Silero(Box<VadSession>),
    Loudness(Loudness),
}

impl Detector {
    /// How likely each further [`FRAME`] is speech, 0.0 to 1.0. Samples that do not fill a frame
    /// wait for the next call.
    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        if samples.is_empty() {
            return Vec::new();
        }
        match &mut self.judge {
            Judge::Silero(session) => {
                session.stream_feed(samples).map(|result| result.probs).unwrap_or_else(|error| {
                    // When in doubt it is speech: words may come out wrong, but none are lost.
                    log::warn!("speech detection failed: {error}");
                    self.judge = Judge::Loudness(Loudness::default());
                    vec![1.0; samples.len() / FRAME]
                })
            }
            Judge::Loudness(loudness) => loudness.push(samples),
        }
    }
}

/// Turns likelihoods into "somebody is speaking", which starts [`Gate::DELAY`] frames late.
#[derive(Default)]
pub(crate) struct Gate {
    speaking: bool,
    above: usize,
}

impl Gate {
    pub const DELAY: usize = SHORTEST - 1;

    pub fn push(&mut self, likely: f32) -> bool {
        if self.speaking {
            self.speaking = likely >= ENDS;
            self.above = 0;
        } else {
            self.above = if likely >= BEGINS { self.above + 1 } else { 0 };
            self.speaking = self.above >= SHORTEST;
        }
        self.speaking
    }
}

/// For the rare computer that cannot run the model: anything clearly louder than the room.
struct Loudness {
    room_db: f32,
    waiting: Vec<f32>,
}

impl Default for Loudness {
    fn default() -> Self {
        Self { room_db: -55.0, waiting: Vec::new() }
    }
}

impl Loudness {
    fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.waiting.extend(samples);
        let whole = self.waiting.len() / FRAME * FRAME;
        let judged =
            self.waiting[..whole].chunks(FRAME).map(|frame| judge(&mut self.room_db, frame)).collect();
        self.waiting.drain(..whole);
        judged
    }
}

fn judge(room_db: &mut f32, frame: &[f32]) -> f32 {
    let power = frame.iter().map(|sample| sample * sample).sum::<f32>() / FRAME as f32;
    let db = 10.0 * power.max(1e-9).log10();
    let speech = db > (*room_db + 12.0).max(-50.0);
    // Falls to a quieter room at once and rises slowly, about 6 dB a second, so speech does not
    // become "the room" between two breaths but a fan does.
    *room_db = db.min(*room_db + 0.2);
    f32::from(speech)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detector() -> Detector {
        let vad = Vad::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources"));
        let detector = vad.detector();
        assert!(matches!(detector.judge, Judge::Silero(_)), "the bundled model must load");
        detector
    }

    fn noise(count: usize, volume: f32) -> Vec<f32> {
        let mut state = 0x2545_f491_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        (0..count).map(|_| volume * next()).collect()
    }

    /// Whether somebody speaks, for every frame.
    fn speaking(mut detector: Detector, sound: &[f32]) -> Vec<bool> {
        let mut gate = Gate::default();
        let likely = sound.chunks(1_600).flat_map(|chunk| detector.push(chunk));
        likely.map(|likely| gate.push(likely)).collect()
    }

    #[test]
    fn silence_noise_and_beeps_are_not_speech() {
        let beep: Vec<f32> = (0..48_000).map(|i| 0.3 * (i as f32 * 0.4).sin()).collect();
        for (name, sound) in [("silence", vec![0.0; 80_000]), ("noise", noise(80_000, 0.01)), ("beep", beep)]
        {
            let speaking = speaking(detector(), &sound);
            assert_eq!(speaking.len(), sound.len() / FRAME, "every frame is judged");
            assert!(!speaking.contains(&true), "{name}");
        }
    }

    #[test]
    fn clicks_do_not_open_the_gate_and_short_dips_do_not_close_it() {
        let mut gate = Gate::default();
        let likely = [0.0, 0.9, 0.9, 0.0, 0.0, 0.9, 0.9, 0.9, 0.4, 0.9, 0.1, 0.4];
        let open: Vec<bool> = likely.map(|likely| gate.push(likely)).to_vec();
        assert_eq!(open.iter().position(|open| *open), Some(5 + Gate::DELAY));
        assert_eq!(open.iter().rposition(|open| *open), Some(9));
    }

    #[test]
    fn loudness_hears_words_over_a_fan() {
        let mut sound = noise(16_000 * 12, 0.02);
        for (sample, word) in sound[16_000 * 9..16_000 * 10].iter_mut().zip(noise(16_000, 0.4)) {
            *sample += word;
        }
        let speaking = speaking(Detector { judge: Judge::Loudness(Loudness::default()) }, &sound);
        let settled = 16_000 * 6 / FRAME;
        let first = settled + speaking[settled..].iter().position(|speaking| *speaking).unwrap();
        let last = speaking.iter().rposition(|speaking| *speaking).unwrap();
        assert!(first.abs_diff(16_000 * 9 / FRAME) <= 1 + Gate::DELAY, "{first}");
        assert!(last.abs_diff(16_000 * 10 / FRAME) <= 1, "{last}");
    }
}
