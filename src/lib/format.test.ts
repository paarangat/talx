import { expect, test } from "vitest";
import { clock, day, daysAgo, duration, fromIsoDate, isoDate, plural, size, usable } from "./format";

const at = (...parts: [number, number, number, number?, number?]) => new Date(...parts).getTime();

test("a day is counted by the calendar, not by 24 hours", () => {
  const morning = at(2026, 11, 24, 0, 5);
  expect(day(at(2026, 11, 23, 23, 55), morning)).toBe("Yesterday");
  expect(day(at(2026, 11, 24, 0, 1), morning)).toBe("Today");
  expect(day(at(2026, 11, 18, 12), morning)).toBe("Friday");
  expect(day(at(2026, 11, 17, 12), morning)).toBe("December 17");
  expect(day(at(2025, 11, 24, 12), morning)).toBe("December 24, 2025");
});

test("a system without a language does not stop the app", () => {
  expect(["de-DE", "C", "", "en_US"].map(usable)).toEqual(["de-DE", "en", "en", "en"]);
});

test("days of 23 and 25 hours still count as one", () => {
  // Both changes of the clock, wherever this runs.
  for (const month of [2, 9])
    for (let date = 1; date < 31; date++)
      expect(daysAgo(at(2026, month, date), at(2026, month, date + 1))).toBe(1);
});

test("local dates survive the round trip", () => {
  expect(isoDate(fromIsoDate("2026-03-01"))).toBe("2026-03-01");
  expect(isoDate(at(2026, 0, 1, 0, 0))).toBe("2026-01-01");
});

test("times and amounts read naturally", () => {
  expect([9, 760, 3727].map(clock)).toEqual(["0:09", "12:40", "1:02:07"]);
  expect([200, 1000, 89_000, 100_000].map(duration)).toEqual([
    "1 second",
    "1 second",
    "89 seconds",
    "2 minutes",
  ]);
  expect([plural(1, "word"), plural(1240, "word")]).toEqual(["1 word", "1,240 words"]);
  expect([size(485_000_000), size(1_620_000_000)]).toEqual(["485 MB", "1.6 GB"]);
});
