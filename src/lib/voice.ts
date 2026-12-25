import type { SessionPhase } from "./bindings";
import { on } from "./ipc";

// The loudness of what is being said now. Kept here, outside React, because it changes 20 times
// a second and only canvases care.

let levels: number[] = [];
let phase: SessionPhase = "idle";
let lastAt = 0;

on("session", (session) => {
  if (session.phase === "starting" && phase !== "starting") levels = [];
  phase = session.phase;
});

on("level", (level) => {
  const now = performance.now();
  // Outside a recording, levels come from the microphone test. A gap means a new test.
  const recording = phase === "listening" || phase === "paused" || phase === "starting";
  if (!recording && now - lastAt > 500) levels = [];
  lastAt = now;
  levels.push(level);
});

/** 0 to 255, 20 a second, since this recording began. */
export const voiceLevels = (): readonly number[] => levels;

/**
 * A steady clock over levels that arrive in small bursts. Call it once per frame; it returns the
 * position to draw as "now", about a tenth of a second behind the newest level.
 */
export function voiceClock() {
  let at = 0;
  let last = 0;
  return (now: number) => {
    const newest = levels.length - 1;
    const behind = newest - 1.5;
    if (!last || Math.abs(behind - at) > 12) at = behind;
    else at += ((now - last) / 1000) * 20 + (behind - at) * 0.06;
    last = now;
    at = Math.min(at, newest);
    return at;
  };
}
