import { locale } from "../../lib/format";
import { layers, line, open, STEP, strokes } from "../../ui/print/draw";

/** The year: a line for every month, a swell for every day. Days to come are the bare line. */

export interface YearDay {
  month: number; // 0 to 11
  day: number; // 1 to 31
  words: number;
}

const monthOf = new Intl.DateTimeFormat(locale, { month: "short" });
/** This many words in a day reach the full height. */
const FULL = 2300;

const measure = (canvas: HTMLElement, width: number, height: number) => {
  const text = Number.parseFloat(getComputedStyle(canvas).fontSize) || 13;
  const left = text * 4;
  return { text, left, row: height / 12, day: (width - left - 2) / 31 };
};

/** Lies between the rise and the fall of a day, so that no two look stamped. */
const lean = ({ day, month }: YearDay) => 0.36 + ((day * 37 + month * 11) % 28) / 100;

function swells(past: readonly YearDay[], width: number) {
  const points = new Float32Array(Math.round((past.length * width) / STEP));
  past.forEach((one, i) => {
    if (!one.words) return;
    const tall = Math.min(1, 0.2 + 0.8 * Math.sqrt(one.words / FULL));
    const wide = (width * 1.9) / STEP;
    const top = lean(one);
    const from = Math.round((i * width - width * 0.45) / STEP);
    for (let k = 0; k < wide; k++) {
      const p = k / wide;
      const at = from + k;
      if (at < 0 || at >= points.length) continue;
      const rise = Math.max(0, p < top ? p / top : (1 - p) / (1 - top)) ** 1.1;
      points[at] = Math.max(points[at] ?? 0, tall * rise);
    }
  });
  return points;
}

/** `days` runs from 1 January to today. */
export function drawYear(
  canvas: HTMLCanvasElement,
  year: number,
  days: readonly YearDay[],
  hot: YearDay | null,
) {
  const page = open(canvas);
  if (!page) return;
  const { g, width, height, colors } = page;
  const { text, left, row, day } = measure(canvas, width, height);
  g.font = `400 ${text}px ${getComputedStyle(canvas).fontFamily}`;
  g.textBaseline = "middle";
  for (let month = 0; month < 12; month++) {
    const y = row * (month + 0.66);
    const past = days.filter((one) => one.month === month);
    const length = new Date(year, month + 1, 0).getDate();
    g.fillStyle = colors.ink2;
    g.fillText(monthOf.format(new Date(year, month, 1)), 0, y);
    if (past.length < length) line(g, left, left + length * day, y, colors.edge, 0.6);
    if (!past.length) continue;
    const set = layers(swells(past, day), { count: 2, soft: 4, edge: 1 });
    strokes(g, set, { x: left, mid: y, up: row * 0.82, down: row * 0.3, width: 0.8, ink: colors.print });
    if (hot?.month !== month) continue;
    g.fillStyle = colors.ink;
    g.fillRect(Math.round(left + (hot.day - 0.5) * day) - 1, y - row * 0.62, 2, row * 0.92);
  }
}

/** The month and the day at a point of the drawing. */
export function dayAt(canvas: HTMLElement, x: number, y: number) {
  const { left, row, day } = measure(canvas, canvas.clientWidth, canvas.clientHeight);
  return { month: Math.floor(y / row), day: Math.floor((x - left) / day) + 1 };
}
