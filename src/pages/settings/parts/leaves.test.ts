import { expect, test } from "vitest";
import type { Settings } from "../../../lib/bindings";
import * as sample from "../../../mock/data";
import { otherComputer, whatLeaves, wordsLeave } from "./leaves";

test.each([
  ["", null],
  ["http://localhost:11434", null],
  ["localhost:8080/v1", null],
  ["http://talx.localhost/v1", null],
  ["http://127.0.0.1:1234", null],
  ["127.8.8.8:1234", null],
  ["http://[::1]:8080", null],
  ["http://192.168.1.20:11434", "192.168.1.20"],
  ["studio.local:8080/v1", "studio.local"],
  // Looks like this computer, but is not.
  ["https://localhost.example.com/v1", "localhost.example.com"],
  ["http://127.0.0.1.example.com", "127.0.0.1.example.com"],
])("an address %j leads to %j", (address, host) => {
  expect(otherComputer(address)).toBe(host);
});

const UPDATES = "A check for new versions, to GitHub";

test.each<[string, { [K in keyof Settings]?: Partial<Settings[K]> }, string[]]>([
  ["nothing was changed", {}, [UPDATES]],
  ["updates are off", { general: { checkForUpdates: false } }, []],
  ["speech is online", { speech: { place: "cloud" } }, ["Your recordings, to Groq", UPDATES]],
  ["writing is online", { writing: { provider: "anthropic" } }, ["Your text, to Anthropic", UPDATES]],
  ["writing is on this computer", { writing: { provider: "ollama" } }, [UPDATES]],
  [
    "the local program is on another computer",
    { writing: { provider: "ollama", baseUrl: "http://192.168.1.20:11434" } },
    ["Your text, to 192.168.1.20", UPDATES],
  ],
])("what leaves when %s", (_, { general, speech, writing }, expected) => {
  const usual = sample.settings("macos");
  const settings = {
    ...usual,
    general: { ...usual.general, ...general },
    speech: { ...usual.speech, ...speech },
    writing: { ...usual.writing, ...writing },
  };
  const leaving = whatLeaves(settings, sample.providers());
  expect(leaving.map(({ what }) => what)).toEqual(expected);
  expect(wordsLeave(leaving)).toBe(expected.some((what) => what !== UPDATES));
});
