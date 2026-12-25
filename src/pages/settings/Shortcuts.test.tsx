import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { backend } from "../../mock";
import { openSettings, startOver, stored } from "./testing";

beforeEach(startOver);

const change = async (title: string) => {
  const view = await openSettings("shortcuts");
  await view.user.click(await screen.findByRole("button", { name: `Change: ${title}` }));
  return { ...view, field: await screen.findByRole("textbox", { name: `New shortcut: ${title}` }) };
};

test("the keys you press become the shortcut", async () => {
  const calls = vi.spyOn(backend, "call");
  const paused = () => calls.mock.calls.flatMap(([name, args]) => (name === "pause_shortcuts" ? [args] : []));
  const { field } = await change("Talk");
  expect(document.activeElement).toBe(field);
  // Or the old shortcut would start a dictation while you press it.
  expect(paused()).toEqual([{ paused: true }]);
  fireEvent.keyDown(field, { code: "KeyJ", key: "j", ctrlKey: true, altKey: true });
  await screen.findByText("Saved: Ctrl Alt J");
  expect((await stored()).shortcuts.dictate).toBe("Ctrl+Alt+J");
  expect(paused()).toEqual([{ paused: true }, { paused: false }]);
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Change: Talk" }));
});

test("keys that are taken say so and change nothing", async () => {
  const before = await stored();
  const { field } = await change("Talk");
  fireEvent.keyDown(field, { code: "KeyV", key: "v", ctrlKey: true, altKey: true });
  await screen.findByText("Talx already uses this for something else.");
  expect(field.getAttribute("aria-invalid")).toBe("true");
  expect(await stored()).toEqual(before);
});

test("Escape leaves the shortcut as it was", async () => {
  const before = await stored();
  const { field } = await change("Talk");
  fireEvent.keyDown(field, { code: "Escape", key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
  expect(await stored()).toEqual(before);
});

test("Backspace takes a shortcut away, and one press brings the usual one back", async () => {
  const { field, user } = await change("Paste the last dictation again");
  fireEvent.keyDown(field, { code: "Backspace", key: "Backspace" });
  await screen.findByText("Saved: no shortcut");
  expect((await stored()).shortcuts.pasteLast).toBe("");
  await user.click(screen.getByRole("button", { name: "Change: Paste the last dictation again" }));
  await user.click(await screen.findByRole("button", { name: "Back to Ctrl Alt V" }));
  await waitFor(async () => expect((await stored()).shortcuts.pasteLast).toBe("Ctrl+Alt+V"));
});

test("a key that works alone is pressed or picked", async () => {
  const { field, user } = await change("Talk");
  fireEvent.keyDown(field, { code: "ControlRight", key: "Control", ctrlKey: true });
  fireEvent.keyUp(field, { code: "ControlRight", key: "Control" });
  await waitFor(async () => expect((await stored()).shortcuts.dictate).toBe("RightCtrl"));
  await user.click(await screen.findByRole("button", { name: "Change: Talk" }));
  await user.click(await screen.findByRole("button", { name: "Use a single key" }));
  await user.click(await screen.findByRole("menuitem", { name: "Right Alt" }));
  await waitFor(async () => expect((await stored()).shortcuts.dictate).toBe("RightAlt"));
});

test("where apps may not listen for keys, the page shows commands instead", async () => {
  const real = backend.call;
  vi.spyOn(backend, "call").mockImplementation((async (name: "app_info", args: never) => {
    const answer = await real(name, args);
    return name === "app_info" ? { ...answer, globalShortcuts: false } : answer;
  }) as typeof backend.call);
  await openSettings("shortcuts");
  for (const command of ["talx toggle", "talx note", "talx cancel"])
    await screen.findByRole("button", { name: `Copy: ${command}` });
  screen.getByRole("button", { name: "Open keyboard settings" });
  expect(screen.queryByRole("button", { name: /^Change/ })).toBeNull();
});
