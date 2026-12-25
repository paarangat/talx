import { expect, test } from "vitest";
import { keycaps, shortcutFromEvent, singleKeyFromEvent, spokenShortcut } from "./shortcut";

test("a shortcut is shown the way each system writes it", () => {
  expect(keycaps("Cmd+Shift+Space", "macos")).toEqual(["⇧", "⌘", "Space"]);
  expect(keycaps("Ctrl+Alt+Space", "windows")).toEqual(["Ctrl", "Alt", "Space"]);
  expect(keycaps("Cmd+D", "linux")).toEqual(["Super", "D"]);
  expect(keycaps("RightAlt", "macos")).toEqual(["Right ⌥"]);
  expect(keycaps("", "macos")).toEqual([]);
});

test("screen readers get words instead of signs", () => {
  expect(spokenShortcut("Alt+Space", "macos")).toBe("Option Space");
  expect(spokenShortcut("RightCmd", "macos")).toBe("Right Command");
});

test("pressed keys become a shortcut by place, not by letter", () => {
  const press = (code: string, more: KeyboardEventInit = {}) =>
    new KeyboardEvent("keydown", { code, ...more });
  // Option+D types "∂" on a Mac; the key is still D.
  expect(shortcutFromEvent(press("KeyD", { key: "∂", altKey: true }))).toBe("Alt+D");
  expect(shortcutFromEvent(press("Digit1", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+1");
  expect(shortcutFromEvent(press("AltLeft", { altKey: true }))).toBeNull();
  expect(singleKeyFromEvent(press("AltRight"))).toBe("RightAlt");
  expect(singleKeyFromEvent(press("AltLeft"))).toBeNull();
});
