//! What the app and its engine process say to each other.
//!
//! A message is `[u32 length][JSON][u32 samples][f32 samples]`, everything little endian.

use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::path::PathBuf;

/// The first thing an engine process writes. Anything before it, from a library or a wrapper
/// script, is skipped; anything but it means the wrong program was started.
pub(super) const HELLO: &[u8] = b"\0talx-engine-1\0";

/// Far above any real message. A larger number means the two sides are out of step.
const MOST_JSON: u32 = 4 << 20;
const MOST_SAMPLES: u32 = 256 << 20;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Ask {
    pub id: u64,
    pub model: PathBuf,
    /// Without the graphics card. Used after a crash.
    pub careful: bool,
    /// `None` only loads the model.
    pub hear: Option<Hear>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Hear {
    pub language: Option<String>,
    pub vocabulary: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Answer {
    pub id: u64,
    pub result: Result<Words, Fault>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Words {
    pub text: String,
    pub language: Option<String>,
    /// Without loading the model.
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Fault {
    /// The model file cannot be used.
    BrokenModel,
    /// The processor lacks instructions the engine needs.
    OldProcessor,
    /// This one request did not work.
    Failed,
}

pub(super) fn encode(message: &impl Serialize, samples: &[f32]) -> io::Result<Vec<u8>> {
    let json = serde_json::to_vec(message)?;
    let mut bytes = Vec::with_capacity(8 + json.len() + samples.len() * 4);
    bytes.extend((json.len() as u32).to_le_bytes());
    bytes.extend(&json);
    bytes.extend((samples.len() as u32).to_le_bytes());
    bytes.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    Ok(bytes)
}

pub(super) fn json_length(bytes: [u8; 4]) -> io::Result<usize> {
    length(bytes, MOST_JSON)
}

fn length(bytes: [u8; 4], most: u32) -> io::Result<usize> {
    let length = u32::from_le_bytes(bytes);
    if length > most {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "message too long"));
    }
    Ok(length as usize)
}

/// Reads one [`Ask`] and its samples.
pub(super) fn read_ask(from: &mut impl Read) -> io::Result<(Ask, Vec<f32>)> {
    let mut size = [0; 4];
    from.read_exact(&mut size)?;
    let mut json = vec![0; json_length(size)?];
    from.read_exact(&mut json)?;
    from.read_exact(&mut size)?;
    let mut samples = vec![0; length(size, MOST_SAMPLES)? * 4];
    from.read_exact(&mut samples)?;
    let samples = samples
        .chunks_exact(4)
        .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .collect();
    Ok((serde_json::from_slice(&json)?, samples))
}

/// Writes one [`Answer`]. Answers carry no samples, so they end after the JSON.
pub(super) fn write_answer(to: &mut impl Write, answer: &Answer) -> io::Result<()> {
    let json = serde_json::to_vec(answer)?;
    to.write_all(&(json.len() as u32).to_le_bytes())?;
    to.write_all(&json)?;
    to.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_survives_the_trip_and_a_torn_one_is_an_error() {
        let ask = Ask {
            id: 7,
            model: "/models/é.gguf".into(),
            careful: true,
            hear: Some(Hear { language: Some("hi".into()), vocabulary: vec!["Zürich".into()] }),
        };
        let samples = [0.25, -1.0, f32::MIN_POSITIVE];
        let bytes = encode(&ask, &samples).unwrap();
        assert_eq!(read_ask(&mut bytes.as_slice()).unwrap(), (ask, samples.to_vec()));
        for cut in [0, 3, 10, bytes.len() - 1] {
            assert!(read_ask(&mut &bytes[..cut]).is_err());
        }
        assert!(read_ask(&mut [0xff; 64].as_slice()).is_err(), "must not ask for 4 GB of memory");
    }
}
