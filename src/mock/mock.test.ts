import { readFileSync } from "node:fs";
import { expect, test, vi } from "vitest";
import { backend } from ".";
import { models } from "./data";

test("a recording ends as a dictation in the history", async () => {
  const phases: string[] = [];
  const off = backend.on("session", (state) => phases.push(state.phase));
  const all = { query: { text: "", before: null, since: null, limit: 9999 } };
  const before = (await backend.call("list_dictations", all)).length;
  await backend.call("start_dictation", { mode: "handsFree", noteId: null });
  await vi.waitFor(() => expect(phases).toContain("listening"));
  await backend.call("stop_dictation", {});
  await vi.waitFor(() => expect(phases).toContain("written"), { timeout: 3000 });
  off();
  expect(phases.filter((phase, i) => phase !== phases[i - 1])).toEqual([
    "starting",
    "listening",
    "hearing",
    "tidying",
    "written",
  ]);
  expect(await backend.call("list_dictations", all)).toHaveLength(before + 1);
});

test("putting a change back gives the words said and drops the change", async () => {
  const [first] = await backend.call("list_dictations", {
    query: { text: "", before: null, since: null, limit: 1 },
  });
  const before = await backend.call("get_dictation", { id: first?.id ?? "" });
  const change = before.changes[0];
  if (!change) throw new Error("the newest sample dictation has changes");
  const after = await backend.call("put_back", { id: before.dictation.id, changeId: change.id });
  expect(after.changes.map((one) => one.id)).not.toContain(change.id);
  expect(after.dictation.text).not.toBe(before.dictation.text);
});

test("the sample models are the ones Talx really offers", () => {
  const catalog = readFileSync("crates/talx-engine/src/local/catalog.rs", "utf8");
  const real = (field: string) =>
    [...catalog.matchAll(new RegExp(`^ {8}${field}: "?(.+?)"?,$`, "gm"))].map(([, value]) => value);
  const samples = models();
  expect(samples.map(({ id }) => id)).toEqual(real("id"));
  expect(samples.map(({ name }) => name)).toEqual(real("name"));
  expect(samples.map(({ blurb }) => blurb)).toEqual(real("blurb"));
  expect(samples.map(({ languageNote }) => languageNote)).toEqual(real("language_note"));
  expect(samples.map(({ licence }) => licence)).toEqual(real("licence"));
  expect(samples.map(({ credit }) => credit)).toEqual(real("credit"));
  expect(samples.map(({ sizeBytes }) => sizeBytes)).toEqual(
    real("bytes").map((bytes) => Number(bytes?.replaceAll("_", ""))),
  );
});
