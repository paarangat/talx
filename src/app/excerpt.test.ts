import { expect, test } from "vitest";
import { excerpt } from "./excerpt";

test("a late match is moved to where it can be seen", () => {
  const text =
    "Thanks for sending everything over so quickly. Two things before we sign the contract tomorrow.";
  const [before, match, after] = excerpt(text, "CONTRACT");
  expect(match).toBe("contract");
  expect(before.length).toBeLessThan(40);
  expect(before.startsWith("… ")).toBe(true);
  expect(text.endsWith(before.slice(2) + match + after)).toBe(true);
});

test("an early match leaves the text alone", () => {
  expect(excerpt("Sign the contract.", "contract")).toEqual(["Sign the ", "contract", "."]);
  expect(excerpt("Nothing here.", "contract")).toEqual(["Nothing here.", "", ""]);
});
