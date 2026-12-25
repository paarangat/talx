import { expect, test } from "vitest";
import { place } from "./drawBand";
import { oneWord, replaceWord } from "./oneWord";
import { streakLine } from "./streak";

test("only a corrected name or term is offered for the dictionary", () => {
  expect(oneWord("Ask Elia, please.", "Ask Ilya, please.")).toEqual({ heard: "Elia", word: "Ilya" });
  expect(oneWord("We use tail scale", "We use Tailscale")).toBeNull();
  expect(oneWord("That is good.", "That is great.")).toBeNull();
  expect(oneWord("Hi Ana.", "Hi Ana!")).toBeNull();
  expect(oneWord("Ask Elia or Jonas.", "Ask Ilya or Yonas.")).toBeNull();
});

test("a taught word is replaced only where it stands alone", () => {
  expect(replaceWord("An elia, Elia's and elias.", "elia", "Ilya")).toBe("An Ilya, Ilya's and elias.");
  expect(replaceWord("Costs a.b not aXb", "a.b", "$&")).toBe("Costs $& not aXb");
});

test("the line about days in a row fits the run", () => {
  const june = { bestStreak: 21, bestStreakSince: "2026-06-02" };
  expect(streakLine({ streak: 19, ...june })).toBe(
    "19 days in a row. Two more and you match June, your longest.",
  );
  expect(streakLine({ streak: 5, ...june })).toBe("5 days in a row. Your longest run is 21 days, in June.");
  expect(streakLine({ streak: 0, ...june })).toBe("Your longest run is 21 days, in June.");
  expect(streakLine({ ...june, streak: 21 })).toBe("21 days in a row, your longest so far.");
  expect(streakLine({ streak: 0, bestStreak: 0, bestStreakSince: null })).toMatch(/^Every day/);
});

test("the prints of a day fill the band and never leave it", () => {
  for (const count of [3, 14, 30, 200]) {
    const spots = place(
      Array.from({ length: count }, (_, i) => 2 + (i % 9) * 11),
      816,
      18,
    );
    const end = spots.at(-1);
    expect((end?.x ?? 0) + (end?.width ?? 0)).toBeLessThanOrEqual(816.001);
    expect(spots.every((spot) => spot.width >= 0)).toBe(true);
  }
  // One short sentence stays small instead of filling the page.
  expect(place([4], 816)[0]?.width).toBe(68);
});
