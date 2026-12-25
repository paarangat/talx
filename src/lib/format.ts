// Times, dates, sizes and counts, in the way the reader's own system writes them.

const DAY = 86_400_000;

/** The reader's own language. Linux without a language set reports "C", which is not one to `Intl`. */
export function usable(tag: string): string {
  try {
    return Intl.getCanonicalLocales(tag)[0] ?? "en";
  } catch {
    return "en";
  }
}

export const locale = usable(navigator.language);

const timeOf = new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" });
const dateOf = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long" });
const dateYearOf = new Intl.DateTimeFormat(locale, { day: "numeric", month: "long", year: "numeric" });
const weekdayOf = new Intl.DateTimeFormat(locale, { weekday: "long" });
const count = new Intl.NumberFormat(locale);

export const number = (n: number) => count.format(n);

/** "3:46 pm" or "15:46" */
export const time = (ms: number) =>
  timeOf.format(ms).replace(/\s?([AP])M$/, (_, half) => ` ${half.toLowerCase()}m`);

/** The time without am or pm, for places where the order already says it. */
export const shortTime = (ms: number) => time(ms).replace(/\s?[ap]m$/i, "");

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** Whole local days between a moment and now. Rounds, because clock changes make 23 and 25 hour days. */
export const daysAgo = (ms: number, now = Date.now()) => Math.round((startOfDay(now) - startOfDay(ms)) / DAY);

/** "Today", "Yesterday", "Tuesday", "18 December", "3 March 2025" */
export function day(ms: number, now = Date.now()): string {
  const ago = daysAgo(ms, now);
  if (ago === 0) return "Today";
  if (ago === 1) return "Yesterday";
  if (ago > 1 && ago < 7) return weekdayOf.format(ms);
  return (new Date(ms).getFullYear() === new Date(now).getFullYear() ? dateOf : dateYearOf).format(ms);
}

export const dayAndTime = (ms: number, now = Date.now()) => `${day(ms, now)}, ${time(ms)}`;

/** The local date as "2026-12-24", the way the app counts days. */
export function isoDate(ms: number): string {
  const d = new Date(ms);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

/** Local midnight of "2026-12-24". */
export function fromIsoDate(date: string): number {
  const [year = 1970, month = 1, dayOfMonth = 1] = date.split("-").map(Number);
  return new Date(year, month - 1, dayOfMonth).getTime();
}

/** "0:09", "12:40", "1:02:07" */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const parts =
    s >= 3600 ? [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60] : [Math.floor(s / 60), s % 60];
  return parts.map((part, i) => (i ? String(part).padStart(2, "0") : part)).join(":");
}

/** "12 seconds", "1 minute 40" is never needed: rounds to one unit. */
export function duration(ms: number): string {
  const s = Math.max(1, Math.round(ms / 1000));
  if (s < 90) return plural(s, "second");
  return plural(Math.round(s / 60), "minute");
}

/** "1 word", "1,240 words" */
export const plural = (n: number, one: string, many = `${one}s`) => `${number(n)} ${n === 1 ? one : many}`;

/** "485 MB", "1.6 GB". Decimal units, like the system's own file sizes. */
export function size(bytes: number): string {
  if (bytes >= 1e9)
    return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bytes / 1e9)} GB`;
  return `${number(Math.round(bytes / 1e6))} MB`;
}
