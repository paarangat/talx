import { useEffect, useState } from "react";
import type { Mark, SessionState } from "../lib/bindings";
import { call, on } from "../lib/ipc";
import { isListening } from "../lib/queries";

export type Outcome = { marks: Mark[] } | { trouble: string };

const plain = (text: string): Outcome => ({ marks: [{ kind: "same", text, change: null }] });

/** What was written, with everything that was tidied up if that can be known. */
async function written({ live, dictationId }: SessionState, heard: string): Promise<Outcome> {
  // Practice is not kept. A dictation that was started another way is, with all its changes.
  if (dictationId) return { marks: (await call("get_dictation", { id: dictationId })).marks };
  const text = live?.settled ?? "";
  // The words seen while talking show what the style took out, as long as it comes to the same text.
  const style = heard && (await call("list_styles")).find((one) => one.builtIn && !one.apps.length);
  const preview = style ? await call("preview_style", { style, sample: heard }) : null;
  return preview && (!text || preview.text === text) ? preview : plain(text || heard);
}

/** The result of the last try. Null before the first and while somebody is talking. */
export function usePractice(): Outcome | null {
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  useEffect(() => {
    let heard = "";
    return on("session", (session) => {
      const { phase, live, problem } = session;
      if (phase === "starting") {
        heard = "";
        setOutcome(null);
      } else if (isListening(session) && live) heard = `${live.settled} ${live.moving}`.trim();
      else if (phase === "written" || phase === "copied")
        written(session, heard).then(setOutcome, () => setOutcome(plain(heard)));
      else if (phase === "nothingHeard")
        setOutcome({ trouble: problem?.message ?? "Talx heard no speech. Try again, a little louder." });
      else if (phase === "failed")
        setOutcome({ trouble: problem?.message ?? "Something went wrong. Try again." });
    });
  }, []);
  return outcome;
}
