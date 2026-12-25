/** Two soft notes at the chosen volume, like the ones at the start and end of a dictation. */
export function playSample(volume: number) {
  const context = new AudioContext();
  const notes = [
    { pitch: 520, at: 0 },
    { pitch: 780, at: 0.09 },
  ];
  for (const { pitch, at } of notes) {
    const start = context.currentTime + at;
    const tone = new OscillatorNode(context, { frequency: pitch });
    const gain = new GainNode(context, { gain: 0 });
    gain.gain.linearRampToValueAtTime(volume * 0.4, start + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.22);
    tone.connect(gain).connect(context.destination);
    tone.start(start);
    tone.stop(start + 0.24);
  }
  setTimeout(() => context.close(), 600);
}
