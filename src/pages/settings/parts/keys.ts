import type { ShortcutSettings } from "../../../lib/bindings";
import { platform } from "../../../lib/platform";

export type ShortcutAction = keyof ShortcutSettings;

const mac = platform === "macos";

/** Same as `ShortcutSettings` in `Settings::default()` in Rust. */
export const STANDARD: ShortcutSettings = mac
  ? {
      dictate: "Alt+Space",
      editSelection: "Alt+Shift+Space",
      pasteLast: "Cmd+Ctrl+V",
      quickNote: "",
      cancel: "Escape",
    }
  : {
      dictate: "Ctrl+Shift+Space",
      editSelection: "Ctrl+Alt+Space",
      pasteLast: "Ctrl+Alt+V",
      quickNote: "",
      cancel: "Escape",
    };

/** Keys that work alone. A web page cannot see all of them, so they are also in a menu. */
export const SINGLE_KEYS = mac
  ? ["RightAlt", "RightCmd", "RightCtrl", "RightShift", "Fn", "Mouse3", "Mouse4", "Mouse5"]
  : ["RightAlt", "RightCtrl", "RightShift", "Mouse3", "Mouse4", "Mouse5"];

export const isSingleKey = (keys: string) => SINGLE_KEYS.includes(keys);
