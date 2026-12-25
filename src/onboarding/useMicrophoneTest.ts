import { useEffect, useState } from "react";
import type { Problem } from "../lib/bindings";
import { call, on } from "../lib/ipc";
import { asProblem } from "../lib/problems";

/** Louder than a quiet room, for as long as a word takes. */
const LOUD = 50;
const ENOUGH = 8;
const SILENT_MS = 6000;

export type Hearing = "waiting" | "silent" | "heard";

/** Listens without recording. `round` starts it again, after another microphone was chosen. */
export function useMicrophoneTest(running: boolean, round: number) {
  const [hearing, setHearing] = useState<Hearing>("waiting");
  const [problem, setProblem] = useState<Problem | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new round is the reason to start again
  useEffect(() => {
    if (!running) return;
    setHearing("waiting");
    setProblem(null);
    let loud = 0;
    const stop = on("level", (level) => {
      if (level > LOUD && ++loud === ENOUGH) setHearing("heard");
    });
    const silence = setTimeout(() => setHearing((now) => (now === "waiting" ? "silent" : now)), SILENT_MS);
    call("test_microphone", { on: true }).catch((error) => setProblem(asProblem(error)));
    return () => {
      stop();
      clearTimeout(silence);
      call("test_microphone", { on: false }).catch(() => {});
    };
  }, [running, round]);
  return { hearing, problem };
}
