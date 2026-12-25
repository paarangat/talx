import type { ReactNode } from "react";
import { platform } from "../lib/platform";

export type StepName = "microphone" | "voice" | "typing" | "try";

/** Windows lets every app type into the others, so there is nothing to allow. */
export const STEPS: StepName[] =
  platform === "windows" ? ["microphone", "voice", "try"] : ["microphone", "voice", "typing", "try"];

/** The way through, handed to every step. */
export interface Way {
  /** "Step 2 of 4" */
  place: ReactNode;
  /** Null on the first step. */
  back: (() => void) | null;
  next: () => void;
  goTo: (step: StepName) => void;
}

// macOS may close Talx when you allow something, so the place is kept outside the settings, for
// this computer only. Without storage you begin at the first step again.
const KEY = "talx.onboarding";

export function savedStep(): StepName | null {
  try {
    return STEPS.find((step) => step === localStorage.getItem(KEY)) ?? null;
  } catch {
    return null;
  }
}

export function saveStep(step: StepName | null) {
  try {
    if (step) localStorage.setItem(KEY, step);
    else localStorage.removeItem(KEY);
  } catch {
    // Nothing to do: see above.
  }
}
