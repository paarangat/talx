import { expect, test } from "vitest";
import { findPlaces } from "./navigation";

test("a search finds pages and single settings, names first", () => {
  const first = (words: string) => findPlaces(words)[0]?.to;
  expect(first("microphone")).toBe("settings/sound#microphone");
  expect(first("Dark")).toBe("settings/appearance#theme");
  expect(first("text size")).toBe("settings/appearance#text-size");
  expect(first("dict")).toBe("dictionary");
  expect(first("hotkey talk")).toBe("settings/shortcuts#talk");
  expect(findPlaces("appearance")).toHaveLength(4);
  expect(findPlaces("zzz")).toEqual([]);
});
