import { clip, close, layers, line, open, resample, STEP, strokes } from "../../ui/print/draw";

/** Everything said in one day, side by side. Longer speech is wider, but not in proportion. */

export interface Said {
  id: string;
  seconds: number;
  levels: readonly number[];
}
export interface Spot {
  x: number;
  width: number;
}

const gapFor = (count: number) => (count > 40 ? 2 : count > 20 ? 5 : 14);

/** Where each print goes. `room` is extra air before the last one, the voice being heard now. */
export function place(seconds: readonly number[], width: number, room = 0): Spot[] {
  const gap = gapFor(seconds.length);
  const total = seconds.reduce((sum, s) => sum + Math.sqrt(s), 0) || 1;
  const scale = Math.max(0, Math.min(34, (width - room - gap * (seconds.length - 1)) / total));
  let x = 0;
  return seconds.map((s, i) => {
    if (i && i === seconds.length - 1) x += room;
    const spot = { x, width: Math.sqrt(s) * scale };
    x += spot.width + gap;
    return spot;
  });
}

const shapes = new WeakMap<readonly number[], { width: string; set: Float32Array[] }>();

function shape({ seconds, levels }: Said, width: number, moving: boolean) {
  const key = width.toFixed(1);
  const known = shapes.get(levels);
  if (known?.width === key && !moving) return known.set;
  const points = Math.max(6, Math.round(width / STEP));
  const set = close(
    layers(resample(levels, points), {
      count: width < 14 ? 2 : width < 40 ? 4 : 5,
      soft: Math.min(12, 1 + width / 11),
      edge: width < 30 ? 0.6 : 1.2,
      height: 0.42 + 0.58 * Math.min(1, Math.sqrt(seconds / 80)),
    }),
    Math.max(2, Math.min(40, points * 0.34)),
  );
  shapes.set(levels, { width: key, set });
  return set;
}

interface Look {
  /** The one pointed at; the others step back. */
  hot: string | null;
  /** The last one is live voice, or was until just now: 0 is all in the live colour, 1 is set. */
  setting: number | null;
  room: number;
}

export function drawBand(canvas: HTMLCanvasElement, day: readonly Said[], { hot, setting, room }: Look) {
  const page = open(canvas);
  if (!page) return;
  const { g, width: W, height: H, colors } = page;
  const pen = { mid: H * 0.5, up: H * 0.46, down: H * 0.31 };
  line(g, 0, W, pen.mid, colors.print, 0.45);
  const spots = place(
    day.map((one) => one.seconds),
    W,
    room,
  );
  day.forEach((one, i) => {
    const spot = spots[i];
    if (!spot) return;
    const live = setting !== null && i === day.length - 1;
    const set = shape(one, spot.width, live);
    const at = { ...pen, x: spot.x };
    if (!live) {
      strokes(g, set, { ...at, ink: colors.print, alpha: hot && hot !== one.id ? 0.38 : 1 });
      return;
    }
    const x = spot.x + spot.width * setting;
    clip(g, spot.x - 1, x - spot.x + 1, H, () => strokes(g, set, { ...at, ink: colors.print }));
    clip(g, x, W - x, H, () => strokes(g, set, { ...at, ink: colors.dye }));
  });
}
