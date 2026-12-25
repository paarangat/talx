//! Four short sounds, like a soft marimba. Made in code, so there is nothing to ship or license.

use parking_lot::Mutex;
use rodio::buffer::SamplesBuffer;
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, SampleRate};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Start,
    Stop,
    Written,
    Problem,
}

const SAMPLE_RATE: SampleRate = SampleRate::new(48_000).unwrap();
const MONO: ChannelCount = ChannelCount::new(1).unwrap();
const LENGTH: f32 = 0.24;
/// -18 dBFS
const PEAK: f32 = 0.126;
/// The speaker stays open between the start and the stop of a short dictation, not longer: an
/// open speaker keeps headphones and some computers awake.
const KEEP_OPEN: Duration = Duration::from_secs(10);

/// Returns at once; plays on its own thread. `volume` from 0.0 to 1.0.
pub fn play(sound: Sound, volume: f32) {
    static PLAYER: Mutex<Option<Sender<(Sound, f32)>>> = Mutex::new(None);
    if volume <= 0.0 {
        return;
    }
    let mut player = PLAYER.lock();
    let sent = player.as_ref().is_some_and(|player| player.send((sound, volume)).is_ok());
    if !sent {
        // The first sound, or a sound driver took the thread down.
        let (sender, sounds) = channel();
        let _ = sender.send((sound, volume));
        let started = std::thread::Builder::new().name("sounds".into()).spawn(move || run(&sounds));
        *player = started.is_ok().then_some(sender);
    }
}

fn run(sounds: &Receiver<(Sound, f32)>) {
    let mut speaker: Option<MixerDeviceSink> = None;
    loop {
        let next = match sounds.recv_timeout(KEEP_OPEN) {
            Ok(next) => next,
            Err(RecvTimeoutError::Timeout) => {
                speaker = None;
                match sounds.recv() {
                    Ok(next) => next,
                    Err(_) => return,
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if speaker.is_none() {
            speaker = open();
        }
        // Without a speaker there is nobody to tell.
        if let Some(speaker) = &speaker {
            let samples: Vec<f32> = samples(next.0).iter().map(|sample| sample * next.1.min(1.0)).collect();
            speaker.mixer().add(SamplesBuffer::new(MONO, SAMPLE_RATE, samples));
        }
    }
}

fn open() -> Option<MixerDeviceSink> {
    let opened = DeviceSinkBuilder::from_default_device()
        .and_then(|speaker| speaker.with_error_callback(|_| {}).open_sink_or_fallback());
    let mut speaker = opened.inspect_err(|error| log::info!("no speaker for sounds: {error}")).ok()?;
    speaker.log_on_drop(false);
    Some(speaker)
}

/// Notes as (start in seconds, pitch in Hz, strength). Up means go, down means done.
fn notes(sound: Sound) -> &'static [(f32, f32, f32)] {
    match sound {
        Sound::Start => &[(0.0, 587.33, 0.8), (0.07, 880.0, 1.0)],
        Sound::Stop => &[(0.0, 880.0, 0.8), (0.07, 587.33, 1.0)],
        Sound::Written => &[(0.0, 1174.66, 1.0)],
        Sound::Problem => &[(0.0, 311.13, 1.0), (0.11, 293.66, 1.0)],
    }
}

fn samples(sound: Sound) -> Vec<f32> {
    let rate = SAMPLE_RATE.get() as f32;
    let count = (LENGTH * rate) as usize;
    let mut samples = vec![0.0; count];
    for &(start, pitch, strength) in notes(sound) {
        for (i, sample) in samples.iter_mut().enumerate().skip((start * rate) as usize) {
            *sample += strength * bar(pitch, i as f32 / rate - start);
        }
    }
    // Every note has faded by now, but not to exactly nothing.
    let fade = (0.03 * rate) as usize;
    for (left, sample) in samples.iter_mut().rev().take(fade).enumerate() {
        *sample *= left as f32 / fade as f32;
    }
    let loudest = samples.iter().fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));
    samples.iter().map(|sample| sample / loudest * PEAK).collect()
}

/// A struck wooden bar: its overtone lies two octaves above and dies away much sooner.
fn bar(pitch: f32, seconds: f32) -> f32 {
    let wave = |factor: f32| (std::f32::consts::TAU * pitch * factor * seconds).sin();
    let attack = (seconds / 0.004).min(1.0);
    attack * (wave(1.0) * (-seconds / 0.055).exp() + 0.25 * wave(3.93) * (-seconds / 0.015).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_soft_and_start_and_end_without_a_click() {
        for sound in [Sound::Start, Sound::Stop, Sound::Written, Sound::Problem] {
            let samples = samples(sound);
            assert!(samples.len() <= SAMPLE_RATE.get() as usize / 4);
            let loudest = samples.iter().fold(0.0_f32, |loudest, sample| loudest.max(sample.abs()));
            assert!((loudest - PEAK).abs() < 0.001);
            assert!(samples[0].abs() < 0.001 && samples[samples.len() - 1].abs() < 0.001);
            let steepest =
                samples.windows(2).fold(0.0_f32, |steepest, pair| steepest.max((pair[1] - pair[0]).abs()));
            assert!(steepest < 0.05, "{sound:?} clicks: {steepest}");
        }
    }

    #[test]
    fn a_computer_without_a_speaker_is_no_problem() {
        play(Sound::Start, 0.5);
        play(Sound::Stop, 5.0);
        std::thread::sleep(Duration::from_millis(300));
        play(Sound::Written, 0.0);
    }
}
