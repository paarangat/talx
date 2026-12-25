import { globSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { expect, test } from "vitest";

const read = (file: string) => readFileSync(file, "utf8");

// Nothing else notices `styles.name` without a `.name`: the page just looks a little wrong.
test("every style that is used exists", () => {
  const missing = globSync("src/**/*.tsx").flatMap((file) => {
    const code = read(file);
    return [...code.matchAll(/import (\w+) from "(\.[^"]+\.module\.css)"/g)].flatMap(([line, name, path]) => {
      const css = read(resolve(dirname(file), path ?? ""));
      const used = code.replace(line, "").matchAll(new RegExp(`\\b${name}\\.(\\w+)`, "g"));
      return [...used]
        .map((match) => match[1] ?? "")
        .filter((one) => !new RegExp(`\\.${one}\\b`).test(css))
        .map((one) => `${file}: ${one}`);
    });
  });
  expect(missing).toEqual([]);
});
