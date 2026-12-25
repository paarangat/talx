//! Reads the sound of almost any file.
// The decoding loop is adapted from Handy (https://github.com/cjpais/Handy), MIT,
// Copyright (c) 2025 CJ Pais.

use super::resample::To16k;
use crate::{problem, Result, RATE};
use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecParameters, Decoder, DecoderOptions, CODEC_TYPE_NULL, CODEC_TYPE_OPUS};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, Packet};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use talx_core::{Problem, ProblemKind};

const UNREADABLE: &str = "Talx cannot read this file. Try a wav, mp3, m4a, flac or ogg file.";
const NO_SOUND: &str = "There is no sound in this file.";
const DAMAGED: &str = "This file is damaged and cannot be read.";

/// wav, mp3, m4a/aac, flac, ogg/opus, and the sound of mp4/mov where the codec allows it.
pub fn read_file(path: &Path) -> Result<Vec<f32>> {
    // Files come from anywhere. A decoder that trips over a broken one must not take more down.
    std::panic::catch_unwind(|| decode(path)).unwrap_or_else(|_| Err(cannot(DAMAGED)))
}

fn cannot(message: &str) -> Problem {
    problem(ProblemKind::Unknown, message)
}

fn decode(path: &Path) -> Result<Vec<f32>> {
    let file = File::open(path).map_err(|error| {
        cannot(match error.kind() {
            ErrorKind::NotFound => "This file is no longer there.",
            ErrorKind::PermissionDenied => "Talx is not allowed to open this file.",
            _ => "This file could not be opened.",
        })
    })?;
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let probed = symphonia::default::get_probe().format(
        &hint,
        source,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    );
    let mut format = probed.map_err(|_| cannot(UNREADABLE))?.format;
    let track = format.tracks().iter().find(|track| {
        track.codec_params.codec != CODEC_TYPE_NULL && track.codec_params.sample_rate.is_some()
    });
    let track = track.ok_or_else(|| cannot(NO_SOUND))?;
    let track_id = track.id;
    let mut codec = Codec::new(&track.codec_params)?;

    let mut sound: Option<To16k> = None;
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            // Also how the file of a killed recording may end; what is there counts.
            Err(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => break,
            Err(_) if sound.is_some() => break,
            Err(_) => return Err(cannot(DAMAGED)),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let Some((rate, mono)) = codec.decode(&packet)? else {
            continue;
        };
        let sound = match &mut sound {
            Some(sound) if sound.rate() == rate => sound,
            Some(_) => return Err(cannot(DAMAGED)),
            None => sound.insert(To16k::new(rate).map_err(|_| cannot(UNREADABLE))?),
        };
        sound.push(mono.iter().copied()).map_err(|_| cannot(DAMAGED))?;
    }
    let sound = sound.ok_or_else(|| cannot(NO_SOUND))?;
    sound.finish().map_err(|_| cannot(DAMAGED))
}

enum Codec {
    Usual {
        decoder: Box<dyn Decoder>,
        buffer: Option<SampleBuffer<f32>>,
        mono: Vec<f32>,
    },
    /// Voice notes from phones. Symphonia reads the container but not the codec.
    Opus {
        decoder: Box<opus_decoder::OpusDecoder>,
        skip: usize,
        mono: Vec<f32>,
    },
}

impl Codec {
    fn new(params: &CodecParameters) -> Result<Self> {
        if params.codec == CODEC_TYPE_OPUS {
            // "OpusHead": the channel mapping is at byte 18, 0 for mono and stereo.
            let header = params.extra_data.as_deref().unwrap_or_default();
            if header.get(18).is_some_and(|&mapping| mapping != 0) {
                return Err(cannot(UNREADABLE));
            }
            let skip = header.get(10..12).map_or(0, |skip| u16::from_le_bytes([skip[0], skip[1]]) as usize);
            let decoder = opus_decoder::OpusDecoder::new(RATE, 1).map_err(|_| cannot(UNREADABLE))?;
            let mono = vec![0.0; decoder.max_frame_size_per_channel()];
            // Counted at 48 kHz whatever the file says.
            return Ok(Self::Opus { decoder: Box::new(decoder), skip: skip / 3, mono });
        }
        let decoder = symphonia::default::get_codecs()
            .make(params, &DecoderOptions::default())
            .map_err(|_| cannot(UNREADABLE))?;
        Ok(Self::Usual { decoder, buffer: None, mono: Vec::new() })
    }

    /// The sample rate and the sound of one packet. A damaged packet loses only its own sound.
    fn decode(&mut self, packet: &Packet) -> Result<Option<(u32, &[f32])>> {
        match self {
            Self::Opus { decoder, skip, mono } => {
                let Ok(count) = decoder.decode_float(&packet.data, mono, false) else {
                    return Ok(None);
                };
                let skipped = count.min(*skip);
                *skip -= skipped;
                Ok(Some((RATE, &mono[skipped..count])))
            }
            Self::Usual { decoder, buffer, mono } => {
                let decoded = match decoder.decode(packet) {
                    Ok(decoded) => decoded,
                    Err(Error::DecodeError(_)) => return Ok(None),
                    Err(_) => return Err(cannot(DAMAGED)),
                };
                let spec = *decoded.spec();
                let channels = spec.channels.count().max(1);
                let buffer = match buffer {
                    Some(buffer) if buffer.capacity() >= decoded.capacity() * channels => buffer,
                    _ => buffer.insert(SampleBuffer::new(decoded.capacity() as u64, spec)),
                };
                buffer.copy_interleaved_ref(decoded);
                mono.clear();
                mono.extend(
                    buffer
                        .samples()
                        .chunks_exact(channels)
                        .map(|frame| frame.iter().sum::<f32>() / channels as f32),
                );
                Ok(Some((spec.rate, mono)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stereo_at_another_rate() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("stereo.wav");
        let mut bytes = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
        bytes.extend(44_100u32.to_le_bytes());
        bytes.extend((44_100u32 * 4).to_le_bytes());
        bytes.extend(b"\x04\0\x10\0data");
        bytes.extend((44_100u32 * 4).to_le_bytes());
        for i in 0..44_100 {
            let left = (20_000.0 * (i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin()) as i16;
            bytes.extend(left.to_le_bytes());
            bytes.extend(0i16.to_le_bytes());
        }
        let size = bytes.len() as u32 - 8;
        bytes[4..8].copy_from_slice(&size.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        let sound = read_file(&path).unwrap();
        assert!(sound.len().abs_diff(16_000) <= 1);
        let peak = sound.iter().copied().fold(0.0, f32::max);
        assert!((peak - 0.305).abs() < 0.02, "both channels count: {peak}");
    }

    #[test]
    fn says_what_is_wrong_with_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("letter.mp3");
        std::fs::write(&path, "Dear Sir or Madam").unwrap();
        assert_eq!(read_file(&path).unwrap_err().message, UNREADABLE);
        assert_eq!(
            read_file(&folder.path().join("nothing.wav")).unwrap_err().message,
            "This file is no longer there."
        );
    }
}
