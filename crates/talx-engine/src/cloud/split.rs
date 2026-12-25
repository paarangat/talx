//! Cutting a recording that is too big for a provider, where nobody speaks.

use super::flac;
use crate::RATE;

pub(super) struct Sound {
    pub flac: Vec<u8>,
    pub seconds: f32,
}

/// Encodes the recording, in one piece if the provider takes it.
pub(super) fn fit(samples: &[f32], max_bytes: usize, max_seconds: f32) -> Vec<Sound> {
    let seconds = samples.len() as f32 / RATE as f32;
    // One second always goes out as it is, or a tiny limit would never end.
    if seconds <= max_seconds {
        let flac = flac::encode(samples);
        if flac.len() <= max_bytes || seconds <= 1.0 {
            return vec![Sound { flac, seconds }];
        }
    }
    let (first, second) = samples.split_at(quiet_middle(samples));
    let mut parts = fit(first, max_bytes, max_seconds);
    parts.extend(fit(second, max_bytes, max_seconds));
    parts
}

/// The quietest 200 ms near the middle.
fn quiet_middle(samples: &[f32]) -> usize {
    let frame = RATE as usize / 5;
    let middle = samples.len() / 2;
    let reach = (samples.len() / 4).min(30 * RATE as usize);
    let loudness = |start: usize| {
        samples[start..start + frame]
            .iter()
            .map(|s| s * s)
            .sum::<f32>()
    };
    (middle - reach..=middle + reach - frame.min(reach))
        .step_by(frame / 4)
        .filter(|start| start + frame <= samples.len())
        .min_by(|a, b| loudness(*a).total_cmp(&loudness(*b)))
        .map_or(middle, |start| start + frame / 2)
}

/// Puts the pieces back together. Chinese, Japanese and Thai do not put spaces between words.
pub(super) fn join(pieces: impl IntoIterator<Item = String>) -> String {
    let spaceless = |c: char| matches!(c, '\u{0E00}'..='\u{0E7F}' | '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{FF00}'..='\u{FFEF}');
    let mut text = String::new();
    for piece in pieces {
        let piece = piece.trim();
        if !piece.is_empty() && text.chars().last().is_some_and(|last| !spaceless(last)) {
            text.push(' ');
        }
        text.push_str(piece);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_in_the_pause() {
        let second = RATE as usize;
        let mut sound = vec![0.5; 100 * second];
        sound[55 * second..56 * second].fill(0.0);
        let parts = fit(&sound, usize::MAX, 60.0);
        assert_eq!(parts.len(), 2);
        assert!(
            (55.0..=56.0).contains(&parts[0].seconds),
            "{}",
            parts[0].seconds
        );
        assert!((parts[0].seconds + parts[1].seconds - 100.0).abs() < 0.001);

        assert_eq!(fit(&sound, usize::MAX, 100.0).len(), 1);
        assert!(fit(&sound, 5_000, 1000.0)
            .iter()
            .all(|part| part.flac.len() <= 5_000 || part.seconds <= 1.0));
    }

    #[test]
    fn joins_pieces() {
        assert_eq!(
            join([
                "Hello there. ".into(),
                String::new(),
                " How are you?".into()
            ]),
            "Hello there. How are you?"
        );
        assert_eq!(join(["你好。".into(), "再见。".into()]), "你好。再见。");
    }
}
