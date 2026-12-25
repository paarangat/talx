import { readFileSync } from "node:fs";
import { expect, test } from "vitest";

const css = readFileSync("src/styles/tokens.css", "utf8");
const block = (selector: string) => {
  const start = css.indexOf(`${selector} {`);
  return Object.fromEntries(
    [...css.slice(start, css.indexOf("}", start)).matchAll(/--([\w-]+): (#\w{6})/g)].map((m) => [m[1], m[2]]),
  ) as Record<string, string>;
};
const light = block(":root");
const themes = { light, dark: { ...light, ...block(':root[data-theme="dark"]') } };

const brightness = (hex = "#000000") => {
  const [r = 0, g = 0, b = 0] = [1, 3, 5]
    .map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a?: string, b?: string) => {
  const [low = 0, high = 0] = [brightness(a), brightness(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
};

test.each(Object.entries(themes))("text and outlines can be read in %s", (_, colors) => {
  const poor: string[] = [];
  const check = (front: string, backs: string[], least: number) => {
    for (const back of backs) {
      const ratio = contrast(colors[front], colors[back]);
      if (ratio < least) poor.push(`${front} on ${back}: ${ratio.toFixed(2)}`);
    }
  };
  check("ink", ["ground", "sheet", "sheet2", "soft", "well", "lift"], 4.5);
  check("ink2", ["ground", "sheet", "sheet2", "lift"], 4.5);
  check("sheet", ["ink", "ink2"], 4.5); // the primary button, and hovered
  check("on-dye", ["dye"], 4.5);
  check("dye", ["sheet"], 4.5);
  check("dye", ["lift"], 3); // drawn there, never written
  check("edge", ["sheet", "lift"], 3);
  check("print", ["sheet", "lift"], 3);
  expect(poor).toEqual([]);
});
