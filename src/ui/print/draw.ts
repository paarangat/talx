// The print. Everything Talx draws.
//
// One flat line that parts into thin layers where there was speech, and closes again.
// Input is the recorded loudness, 20 values a second, 0 to 255. Every function takes a
// <canvas> that already has a CSS size.

/** Px between drawn points. */
export const STEP = 0.5;

export type Ink = "print" | "dye";
type Layer = Float32Array;

const NAMES = ["ink", "ink2", "print", "edge", "dye"] as const;
let colors: Record<(typeof NAMES)[number], string> | null = null;
const watchers = new Set<() => void>();

function readColors() {
  if (colors) return colors;
  const css = getComputedStyle(document.documentElement);
  colors = Object.fromEntries(
    NAMES.map((name) => [name, css.getPropertyValue(`--${name}`).trim() || "#000"]),
  ) as NonNullable<typeof colors>;
  return colors;
}

function colorsChanged() {
  colors = null;
  for (const redraw of watchers) redraw();
}
new MutationObserver(colorsChanged).observe(document.documentElement, {
  attributeFilter: ["data-theme"],
});
for (const query of ["(prefers-contrast: more)", "(forced-colors: active)"])
  matchMedia(query).addEventListener("change", colorsChanged);

/** Runs `redraw` when the theme or the contrast changes. */
export function onColors(redraw: () => void) {
  watchers.add(redraw);
  return () => void watchers.delete(redraw);
}

/** Sizes the bitmap to the element. Null while it has no size or the browser cannot draw. */
export function open(canvas: HTMLCanvasElement) {
  const { clientWidth: width, clientHeight: height } = canvas;
  const g = canvas.getContext("2d");
  if (!g || !width || !height) return null;
  const density = Math.max(2, devicePixelRatio || 1);
  const w = Math.round(width * density);
  const h = Math.round(height * density);
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  g.setTransform(density, 0, 0, density, 0, 0);
  g.clearRect(0, 0, width, height);
  return { g, width, height, colors: readColors() };
}

/** Levels to n points, 0 to 1: mostly the peak, a little of the average, so lively but not spiky. */
export function resample(levels: readonly number[], n: number): Layer {
  const out = new Float32Array(n);
  const at = (i: number) => (levels[Math.min(i, levels.length - 1)] ?? 0) / 255;
  for (let i = 0; i < n; i++) {
    const from = (i / n) * levels.length;
    const to = ((i + 1) / n) * levels.length;
    if (to - from < 1) {
      const k = Math.floor(from);
      out[i] = at(k) * (1 - from + k) + at(k + 1) * (from - k);
      continue;
    }
    let peak = 0;
    let sum = 0;
    let count = 0;
    for (let k = Math.floor(from); k < Math.min(levels.length, Math.ceil(to)); k++) {
      peak = Math.max(peak, at(k));
      sum += at(k);
      count++;
    }
    out[i] = peak * 0.68 + (sum / count) * 0.32;
  }
  return out;
}

function blur(values: Layer, radius: number): Layer {
  if (radius < 1) return values;
  let from = values;
  for (let pass = 0; pass < 2; pass++) {
    const to = new Float32Array(values.length);
    let sum = 0;
    for (let i = -radius; i < values.length; i++) {
      sum += (from[i + radius] ?? 0) - (from[i - radius - 1] ?? 0);
      if (i >= 0) to[i] = sum / (2 * radius + 1);
    }
    from = to;
  }
  return from;
}

interface Shape {
  count: number;
  /** How far the inner layers follow the phrase instead of the syllable, in px. */
  soft: number;
  edge: number;
  /** Scales the tallest point to this height. Leave out to keep the loudness as it is. */
  height?: number;
}

/** Each layer is a thickness laid on the one below, so layers part and close but never cross. */
export function layers(levels: Layer, { count, soft, edge, height }: Shape): Layer[] {
  const out: Layer[] = [];
  const sum = new Float32Array(levels.length);
  for (let k = 1; k <= count; k++) {
    const q = count > 1 ? (count - k) / (count - 1) : 0;
    const layer = blur(levels, Math.round((edge + q * q * soft) / STEP));
    for (let i = 0; i < sum.length; i++) sum[i]! += layer[i]! / count;
    out.push(sum.slice());
  }
  if (height !== undefined) {
    const max = sum.reduce((a, b) => Math.max(a, b), 0.001);
    for (const layer of out) for (let i = 0; i < layer.length; i++) layer[i]! *= height / max;
  }
  return out;
}

/** Closes every layer to the line at both ends, over `ease` points. */
export function close(set: Layer[], ease: number): Layer[] {
  for (const layer of set) {
    for (let i = 0; i < layer.length; i++) {
      const u = Math.max(0, Math.min(1, i / ease, (layer.length - 1 - i) / ease));
      layer[i]! *= u * u * (3 - 2 * u);
    }
  }
  return set;
}

export interface Pen {
  x?: number;
  step?: number;
  /** The line itself, and how far the print reaches above and below it. */
  mid: number;
  up: number;
  down: number;
  width?: number;
  ink: string;
  body?: number;
  outer?: number;
  /** 1 is full ink; less steps back. */
  alpha?: number;
}

export function strokes(g: CanvasRenderingContext2D, set: Layer[], pen: Pen) {
  const { x = 0, step = STEP, mid, up, down, width = 0.85, ink, body = 0.07, outer = 0.7, alpha = 1 } = pen;
  const forward = (layer: Layer, scale: number, start: boolean) => {
    for (let i = 0; i < layer.length; i++) {
      if (!i && start) g.moveTo(x, mid + scale * layer[0]!);
      else g.lineTo(x + i * step, mid + scale * layer[i]!);
    }
  };
  g.strokeStyle = ink;
  g.fillStyle = ink;
  g.lineWidth = width;
  g.lineJoin = "round";
  g.globalAlpha = body * alpha;
  for (const layer of set) {
    g.beginPath();
    forward(layer, -up, true);
    for (let i = layer.length - 1; i >= 0; i--) g.lineTo(x + i * step, mid + down * layer[i]!);
    g.closePath();
    g.fill();
  }
  set.forEach((layer, k) => {
    g.globalAlpha = (1 - ((1 - outer) * (k + 1)) / set.length) * alpha;
    g.beginPath();
    forward(layer, -up, true);
    forward(layer, down, true);
    g.stroke();
  });
  line(g, x, x + ((set[0]?.length ?? 1) - 1) * step, mid, ink, alpha, width);
}

export function line(
  g: CanvasRenderingContext2D,
  from: number,
  to: number,
  y: number,
  ink: string,
  alpha = 1,
  width = 1,
) {
  g.strokeStyle = ink;
  g.globalAlpha = alpha;
  g.lineWidth = width;
  g.beginPath();
  g.moveTo(from, y);
  g.lineTo(to, y);
  g.stroke();
  g.globalAlpha = 1;
}

export function clip(
  g: CanvasRenderingContext2D,
  x: number,
  width: number,
  height: number,
  draw: () => void,
) {
  g.save();
  g.beginPath();
  g.rect(x, 0, Math.max(0, width), height);
  g.clip();
  draw();
  g.restore();
}

/** One recording across the full width. `playhead` 0 to 1 leaves the rest lighter. */
export function drawPrint(
  canvas: HTMLCanvasElement,
  levels: readonly number[],
  { ink = "print", playhead = null }: { ink?: Ink; playhead?: number | null } = {},
) {
  const page = open(canvas);
  if (!page) return;
  const { g, width: W, height: H, colors: c } = page;
  const n = Math.max(2, Math.round(W / STEP));
  const big = H >= 56;
  const count = big ? 5 : H >= 36 ? 3 : 2;
  const soft = big ? 11 : 5;
  const ease = Math.min(big ? 44 : 20, n * 0.3);
  const set = close(layers(resample(levels, n), { count, soft, edge: big ? 1.3 : 0.9, height: 1 }), ease);
  const pen: Pen = { mid: H * 0.57, up: H * 0.54, down: H * 0.37, ink: c[ink] };
  if (playhead === null) return strokes(g, set, pen);
  const x = playhead * W;
  clip(g, 0, x, H, () => strokes(g, set, pen));
  clip(g, x, W - x, H, () => strokes(g, set, { ...pen, alpha: 0.42 }));
  g.fillStyle = c.ink;
  g.fillRect(Math.round(x) - 1, 0, 2, H);
}

export interface LiveLook {
  /** Px a second the line travels. */
  speed?: number;
  count?: number;
  /** Room for the dot at the right. */
  right?: number;
}

/** The moving line: newest sound at the right. `at` is a position in `levels`, see `voiceClock`. */
export function drawLive(
  canvas: HTMLCanvasElement,
  levels: readonly number[],
  at: number,
  { speed = 70, count = 4, right = 4 }: LiveLook = {},
) {
  const page = open(canvas);
  if (!page) return;
  const { g, width: W, height: H, colors: c } = page;
  const end = W - right;
  const points = new Float32Array(Math.round(W / STEP));
  const levelAt = (position: number) => {
    if (position < 0) return 0;
    const k = Math.floor(position);
    const now = levels[k] ?? 0;
    return (now + ((levels[k + 1] ?? now) - now) * (position - k)) / 255;
  };
  for (let i = 0; i < points.length; i++) {
    const x = i * STEP;
    const back = end - x;
    if (back <= 0) break;
    const fade = Math.min(1, ((x / end) * 1.9) ** 1.3, Math.sqrt(back / 7));
    points[i] = (0.04 + 1.1 * levelAt(at - (back / speed) * 20) ** 0.8) * fade;
  }
  const mid = H * 0.54;
  clip(g, 0, end, H, () =>
    strokes(g, layers(points, { count, soft: 4.5, edge: 1.1 }), {
      mid,
      up: H * 0.52,
      down: H * 0.36,
      width: 0.9,
      ink: c.dye,
      body: 0.1,
      outer: 0.8,
    }),
  );
  g.fillStyle = c.dye;
  g.beginPath();
  g.arc(end, mid, 2.2, 0, 7);
  g.fill();
}

/** Finished talking: the live colour sets to copper from left to right. `done` 0 to 1. */
export function drawSetting(canvas: HTMLCanvasElement, levels: readonly number[], done: number) {
  const page = open(canvas);
  if (!page) return;
  const { g, width: W, height: H, colors: c } = page;
  const n = Math.max(2, Math.round(W / STEP));
  const x = W * done;
  const set = close(layers(resample(levels, n), { count: 3, soft: 4.5, edge: 1.1, height: 0.88 }), 26);
  const pen = { mid: H * 0.54, up: H * 0.52, down: H * 0.36, width: 0.9, body: 0.1, outer: 0.8 };
  clip(g, 0, x, H, () => strokes(g, set, { ...pen, ink: c.print }));
  clip(g, x, W - x, H, () => strokes(g, set, { ...pen, ink: c.dye }));
}

/** Nothing said: the line on its own. */
export function drawFlat(canvas: HTMLCanvasElement, inset = 9) {
  const page = open(canvas);
  if (!page) return;
  page.g.lineCap = "round";
  line(page.g, inset, page.width - inset, page.height / 2, page.colors.print, 1, 1.3);
}

/** A download: the line fills with print. */
export function drawProgress(canvas: HTMLCanvasElement, levels: readonly number[], done: number) {
  const page = open(canvas);
  if (!page) return;
  const { g, width: W, height: H, colors: c } = page;
  const mid = H * 0.55;
  const n = Math.max(2, Math.round(W / STEP));
  const set = close(layers(resample(levels, n), { count: 3, soft: 5, edge: 1, height: 1 }), 40);
  line(g, 0, W, mid, c.edge, 0.7);
  clip(g, 0, W * done, H, () => strokes(g, set, { mid, up: H * 0.5, down: H * 0.34, ink: c.print }));
  g.fillStyle = c.print;
  g.fillRect(Math.max(0, W * done - 1), H * 0.1, 2, H * 0.8);
}
