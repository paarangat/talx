/** The same numbers every time for the same seed. */
export function random(seed: number) {
  let state = seed | 0;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const RATE = 20;

/** Loudness as it would be recorded from somebody talking: phrases, syllables and breaths. */
export function speech(seconds: number, seed: number): number[] {
  const next = random(seed * 7919 + 13);
  const levels = new Array<number>(Math.max(8, Math.round(seconds * RATE))).fill(0);
  let t = 0;
  while (t < seconds) {
    const phrase = 1 + next() * 3.4;
    const loud = 0.42 + next() * 0.58;
    let u = 0;
    while (u < phrase && t + u < seconds) {
      const length = 0.13 + next() * 0.17;
      const peak = loud * (next() < 0.3 ? 1 : 0.32 + next() * 0.45) * (1 - (0.4 * u) / phrase);
      for (let i = 0; i < length * RATE + 3; i++) {
        const at = Math.round((t + u) * RATE) + i;
        const x = i / (length * RATE);
        const level = peak * (x < 0.3 ? x / 0.3 : Math.exp(-(x - 0.3) * 2.1));
        if (at < levels.length) levels[at] = Math.max(levels[at] ?? 0, level);
      }
      u += length + (next() < 0.12 ? 0.12 : 0);
    }
    t += phrase + 0.16 + next() * next() * 1.2;
  }
  const max = Math.max(0.01, ...levels);
  return levels.map((level) => Math.round((level / max) * 255));
}

const HERTZ = 8000;

/** A hum as loud as the levels say, as a WAV file: something to hear when a recording is played. */
export function hum(levels: readonly number[]): Blob {
  const samples = new Uint8Array(levels.length * (HERTZ / 20));
  for (let i = 0; i < samples.length; i++) {
    const loud = (levels[Math.floor(i / (HERTZ / 20))] ?? 0) / 255;
    samples[i] = 128 + Math.round(40 * loud * Math.sin((i / HERTZ) * 2 * Math.PI * (130 + 40 * loud)));
  }
  const head = new DataView(new ArrayBuffer(44));
  const word = (at: number, text: string) => {
    for (let i = 0; i < 4; i++) head.setUint8(at + i, text.charCodeAt(i));
  };
  word(0, "RIFF");
  head.setUint32(4, 36 + samples.length, true);
  word(8, "WAVE");
  word(12, "fmt ");
  head.setUint32(16, 16, true);
  head.setUint16(20, 1, true);
  head.setUint16(22, 1, true);
  head.setUint32(24, HERTZ, true);
  head.setUint32(28, HERTZ, true);
  head.setUint16(32, 1, true);
  head.setUint16(34, 8, true);
  word(36, "data");
  head.setUint32(40, samples.length, true);
  return new Blob([head, samples], { type: "audio/wav" });
}
