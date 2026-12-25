//! A small FLAC encoder for 16 kHz mono speech. Uploads get about half as big as a WAV file,
//! without losing anything. Format: RFC 9639.

const BLOCK: usize = 4096;
/// The largest Rice parameter that fits next to the escape code.
const MAX_RICE: u32 = 14;

pub(super) fn encode(samples: &[f32]) -> Vec<u8> {
    let sound: Vec<i32> = samples
        .iter()
        .map(|s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i32)
        .collect();
    let mut file = stream_info(sound.len() as u64);
    file.reserve(sound.len());
    for (number, block) in sound.chunks(BLOCK).enumerate() {
        file.extend(frame(number as u32, block));
    }
    file
}

fn stream_info(total: u64) -> Vec<u8> {
    let mut out = Bits::default();
    out.bytes.extend(b"fLaC");
    out.put(0x80, 8); // the last metadata block, of type "stream info"
    out.put(34, 24);
    out.put(BLOCK as u64, 16);
    out.put(BLOCK as u64, 16);
    out.put(0, 24); // smallest and largest frame: unknown
    out.put(0, 24);
    out.put(u64::from(crate::RATE), 20);
    out.put(0, 3); // one channel
    out.put(15, 5); // 16 bits
    out.put(total, 36);
    out.put(0, 64); // checksum of the sound: not given
    out.put(0, 64);
    out.finish()
}

fn frame(number: u32, block: &[i32]) -> Vec<u8> {
    let whole = block.len() == BLOCK;
    let mut out = Bits::default();
    out.put(0xFFF8, 16);
    out.put(if whole { 0b1100 } else { 0b0111 }, 4);
    out.put(0b0101, 4); // 16 kHz
    out.put(0b0000_100_0, 8); // mono, 16 bits
    number_like_utf8(&mut out, number);
    if !whole {
        out.put(block.len() as u64 - 1, 16);
    }
    let check = crc(&out.bytes, 0x07, 8);
    out.put(check, 8);

    let (order, residual) = best_prediction(block);
    out.put(0b001000 | order as u64, 7);
    out.put(0, 1);
    for &sample in &block[..order] {
        out.put_signed(sample, 16);
    }
    put_residual(&mut out, &residual, order, block.len());

    let mut bytes = out.finish();
    let check = crc(&bytes, 0x8005, 16);
    bytes.extend((check as u16).to_be_bytes());
    bytes
}

/// FLAC's fixed predictors: each order is the difference of the one before.
fn best_prediction(block: &[i32]) -> (usize, Vec<i32>) {
    let mut current = block.to_vec();
    let mut best = (0, current.clone());
    let mut least = u64::MAX;
    for order in 0..=4.min(block.len() - 1) {
        if order > 0 {
            current = current.windows(2).map(|pair| pair[1] - pair[0]).collect();
        }
        let size = current.iter().map(|r| u64::from(r.unsigned_abs())).sum();
        if size < least {
            least = size;
            best = (order, current.clone());
        }
    }
    best
}

/// Rice codes, with the block cut into as many equal parts as pays off.
fn put_residual(out: &mut Bits, residual: &[i32], order: usize, block: usize) {
    let folded: Vec<u32> = residual
        .iter()
        .map(|&r| ((r << 1) ^ (r >> 31)) as u32)
        .collect();
    let cut = |parts: usize| -> Vec<(u32, &[u32])> {
        let size = block / parts;
        let mut rest = &folded[..];
        (0..parts)
            .map(|part| {
                let (now, later) = rest.split_at(if part == 0 { size - order } else { size });
                rest = later;
                (rice_parameter(now), now)
            })
            .collect()
    };
    let cost = |parts: &[(u32, &[u32])]| {
        parts
            .iter()
            .map(|(k, values)| 4 + rice_bits(values, *k))
            .sum::<u64>()
    };
    let (power, parts) = (0..=5)
        .filter(|power| block.is_multiple_of(1 << power) && block >> power > order)
        .map(|power| (power, cut(1 << power)))
        .min_by_key(|(_, parts)| cost(parts))
        // Power 0 always fits: a block is longer than its order.
        .unwrap_or_else(|| (0, cut(1)));
    out.put(0, 2);
    out.put(power as u64, 4);
    for (k, values) in parts {
        out.put(u64::from(k), 4);
        for &value in values {
            for _ in 0..value >> k {
                out.put(0, 1);
            }
            out.put(1, 1);
            out.put(u64::from(value & ((1 << k) - 1)), k);
        }
    }
}

fn rice_parameter(values: &[u32]) -> u32 {
    let mean = values.iter().map(|&v| u64::from(v)).sum::<u64>() / (values.len() as u64).max(1);
    let guess = mean.max(1).ilog2().min(MAX_RICE);
    let next = (guess + 1).min(MAX_RICE);
    if rice_bits(values, next) < rice_bits(values, guess) {
        next
    } else {
        guess
    }
}

fn rice_bits(values: &[u32], k: u32) -> u64 {
    values
        .iter()
        .map(|&v| u64::from(v >> k) + 1 + u64::from(k))
        .sum()
}

fn number_like_utf8(out: &mut Bits, number: u32) {
    if number < 0x80 {
        return out.put(u64::from(number), 8);
    }
    let mut more = 1;
    while number >> (6 * more + 6 - more) != 0 {
        more += 1;
    }
    let marker = !(0xFFu32 >> (more + 1)) & 0xFF;
    out.put(u64::from(marker | number >> (6 * more)), 8);
    for step in (0..more).rev() {
        out.put(u64::from(0x80 | (number >> (6 * step)) & 0x3F), 8);
    }
}

fn crc(bytes: &[u8], polynomial: u32, width: u32) -> u64 {
    let mut sum: u32 = 0;
    for &byte in bytes {
        sum ^= u32::from(byte) << (width - 8);
        for _ in 0..8 {
            sum = if sum >> (width - 1) & 1 == 1 {
                sum << 1 ^ polynomial
            } else {
                sum << 1
            };
        }
        sum &= ((1u64 << width) - 1) as u32;
    }
    u64::from(sum)
}

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    waiting: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u64, bits: u32) {
        for part in [bits.saturating_sub(32), bits.min(32)] {
            let high = if part == bits.min(32) {
                value
            } else {
                value >> 32
            };
            self.waiting = self.waiting << part | high & ((1u64 << part) - 1);
            self.count += part;
            while self.count >= 8 {
                self.count -= 8;
                self.bytes.push((self.waiting >> self.count) as u8);
            }
        }
    }
    fn put_signed(&mut self, value: i32, bits: u32) {
        self.put(value as u32 as u64 & ((1 << bits) - 1), bits);
    }
    fn finish(mut self) -> Vec<u8> {
        if self.count > 0 {
            self.put(0, 8 - self.count);
        }
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An independent decoder must give back every sample, and it checks both checksums.
    #[test]
    fn nothing_is_lost() {
        let mut noise = 1u32;
        let mut random = || {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (noise >> 16) as f32 / 32768.0 - 1.0
        };
        let voice: Vec<f32> = (0..1_000_000)
            .map(|i| (i as f32 * 0.05).sin() * 0.4 * (i as f32 * 0.0003).sin() + random() * 0.002)
            .collect();
        let loud: Vec<f32> = (0..9000).map(|_| random() * 1.2).collect();
        let square: Vec<f32> = (0..5001)
            .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
            .collect();
        for sound in [
            &voice[..],
            &loud,
            &square,
            &voice[..4096],
            &voice[..1],
            &voice[..3],
            &[0.0; 8000],
            &[1.0; 17],
        ] {
            let file = encode(sound);
            let mut reader = claxon::FlacReader::new(&file[..]).unwrap();
            assert_eq!(reader.streaminfo().sample_rate, 16_000);
            let back: Vec<i32> = reader.samples().map(|s| s.unwrap()).collect();
            let sent: Vec<i32> = sound
                .iter()
                .map(|s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i32)
                .collect();
            assert!(back == sent, "{} samples", sound.len());
        }
        assert!(
            encode(&voice).len() < voice.len() * 3 / 2,
            "{}",
            encode(&voice).len()
        );
    }
}
