import type { Problem, ProblemKind, SystemPane } from "./bindings";
import { call } from "./ipc";
import { go } from "./router";

const pane = (which: SystemPane) => ({
  label: "Open system settings",
  run: () => void call("open_system_pane", { pane: which }),
});
/** In the pill window there is no page to go to, so every page is opened through the app. */
const page = (label: string, to: string) => ({
  label,
  run: () => (location.pathname.endsWith("pill.html") ? void call("show_main", { to }) : go(to)),
});

const FIXES: Partial<Record<ProblemKind, { label: string; run: () => void }>> = {
  microphoneDenied: pane("microphone"),
  microphoneMissing: page("Choose a microphone", "settings/sound"),
  microphoneSilent: page("Choose a microphone", "settings/sound"),
  modelMissing: page("Get a voice model", "settings/voice"),
  modelBroken: page("Open voice models", "settings/voice"),
  keyMissing: page("Add your key", "settings/writing"),
  keyRejected: page("Check your key", "settings/writing"),
  writingModelMissing: page("Set up a writing model", "settings/writing"),
  // Asking, not only opening: that also clears the switch of an older Talx, which does nothing.
  pasteBlocked: {
    label: "Open system settings",
    run: () => void call("request_permission", { pane: "typing" }),
  },
  storageFull: page("Open privacy settings", "settings/privacy"),
};

/** What the button next to a problem says and does. Null when there is nothing to press but "Try again". */
export function problemAction(problem: Problem): { label: string; run: () => void } | null {
  const fix = FIXES[problem.kind];
  return fix ? { ...fix, label: problem.action ?? fix.label } : null;
}

/** Commands fail with a `Problem`; anything else is a fault of ours and gets a plain sentence. */
export function asProblem(error: unknown): Problem {
  if (typeof error === "object" && error && "kind" in error && "message" in error) return error as Problem;
  return { kind: "unknown", message: "Something went wrong. Try again.", action: null };
}
