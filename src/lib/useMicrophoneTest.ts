import { useEffect, useState } from "react";
import type { Problem } from "./bindings";
import { call, on } from "./ipc";
import { asProblem } from "./problems";

/** Louder than a quiet room, for as long as a short word takes. */
const LOUD = 50;
const ENOUGH = 8;
const SILENT_MS = 5000;

export type Hearing = "waiting" | "silent" | "heard";

/** Listens without recording. It starts again when `round` changes, for example for another microphone. */
export function useMicrophoneTest(running: boolean, round: string) {
  const [hearing, setHearing] = useState<Hearing>("waiting");
  const [problem, setProblem] = useState<Problem | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new round is the reason to start again
  useEffect(() => {
    if (!running) return;
    setHearing("waiting");
    setProblem(null);
    let loud = 0;
    const stop = [
      on("level", (level) => {
        if (level > LOUD && ++loud === ENOUGH) setHearing("heard");
      }),
      on("test-failed", setProblem),
    ];
    const silence = setTimeout(() => setHearing((now) => (now === "waiting" ? "silent" : now)), SILENT_MS);
    call("test_microphone", { on: true }).catch((error) => setProblem(asProblem(error)));
    return () => {
      for (const one of stop) one();
      clearTimeout(silence);
      call("test_microphone", { on: false }).catch(() => {});
    };
  }, [running, round]);
  return { hearing, problem };
}
