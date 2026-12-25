import type { Platform } from "./bindings";

/** The keys Talx can listen to on their own. Same list as `shortcuts::SINGLE_KEYS` in Rust. */
const SINGLE_KEYS: Record<string, { macos: string; other: string }> = {
  RightAlt: { macos: "Right ⌥", other: "Right Alt" },
  RightCmd: { macos: "Right ⌘", other: "Right Win" },
  RightCtrl: { macos: "Right ⌃", other: "Right Ctrl" },
  RightShift: { macos: "Right ⇧", other: "Right Shift" },
  Fn: { macos: "fn", other: "Fn" },
  Mouse3: { macos: "Middle mouse button", other: "Middle mouse button" },
  Mouse4: { macos: "Mouse button 4", other: "Mouse button 4" },
  Mouse5: { macos: "Mouse button 5", other: "Mouse button 5" },
};

const MODIFIERS: Record<string, { macos: string; windows: string; linux: string }> = {
  Alt: { macos: "⌥", windows: "Alt", linux: "Alt" },
  Ctrl: { macos: "⌃", windows: "Ctrl", linux: "Ctrl" },
  Shift: { macos: "⇧", windows: "Shift", linux: "Shift" },
  Cmd: { macos: "⌘", windows: "Win", linux: "Super" },
};
const MAC_ORDER = ["Ctrl", "Alt", "Shift", "Cmd"];

const NAMES: Record<string, string> = {
  Escape: "Esc",
  Enter: "Enter",
  Backspace: "Backspace",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
};

/** "Alt+Space" becomes ["⌥", "Space"] on a Mac and ["Alt", "Space"] elsewhere. */
export function keycaps(keys: string, platform: Platform): string[] {
  if (!keys) return [];
  const single = SINGLE_KEYS[keys];
  if (single) return [platform === "macos" ? single.macos : single.other];
  const parts = keys.split("+");
  const key = parts.pop() ?? "";
  if (platform === "macos") parts.sort((a, b) => MAC_ORDER.indexOf(a) - MAC_ORDER.indexOf(b));
  return [...parts.map((part) => MODIFIERS[part]?.[platform] ?? part), NAMES[key] ?? key];
}

const SPOKEN: Record<string, string> = {
  "⌥": "Option",
  "⌃": "Control",
  "⇧": "Shift",
  "⌘": "Command",
  "↑": "Up",
  "↓": "Down",
  "←": "Left",
  "→": "Right",
};

/** The same shortcut as a screen reader should say it. */
export function spokenShortcut(keys: string, platform: Platform): string {
  return keycaps(keys, platform)
    .map((cap) => cap.replace(/[⌥⌃⇧⌘↑↓←→]/g, (sign) => SPOKEN[sign] ?? sign))
    .join(" ");
}

const MODIFIER_CODES = /^(Alt|Control|Shift|Meta)(Left|Right)$/;

/** The pressed key as Talx stores it, or null while only modifiers are down. */
export function shortcutFromEvent(event: KeyboardEvent): string | null {
  if (MODIFIER_CODES.test(event.code)) return null;
  const parts = [
    event.metaKey && "Cmd",
    event.ctrlKey && "Ctrl",
    event.altKey && "Alt",
    event.shiftKey && "Shift",
    event.code.replace(/^Key|^Digit/, ""),
  ];
  return parts.filter(Boolean).join("+");
}

/** A lone modifier that was pressed and let go, for "Right Option" and friends. */
export function singleKeyFromEvent(event: KeyboardEvent): string | null {
  const name = {
    AltRight: "RightAlt",
    MetaRight: "RightCmd",
    ControlRight: "RightCtrl",
    ShiftRight: "RightShift",
  };
  return name[event.code as keyof typeof name] ?? null;
}
