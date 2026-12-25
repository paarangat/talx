import { useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { call, on, type Problem, type SessionState } from "../../lib/ipc";
import { asProblem } from "../../lib/problems";
import { isListening, isWriting, keys } from "../../lib/queries";
import { together } from "./words";

export const TIMES = 3;

export type Saying =
  | { step: "idle" }
  | { step: "listening" | "writing"; time: number }
  /** `heard` are the wrong spellings only; empty when Talx got it right. */
  | { step: "done"; heard: string[]; count: number }
  | { step: "failed"; problem: Problem };

interface Run {
  word: string;
  texts: string[];
  /** This time has begun: whatever ends now belongs to it and not to the one before. */
  begun: boolean;
  isOver: (level: number) => boolean;
}

/** One word is over after some sound and then most of a second of quiet, or after eight seconds. */
export function wordEnd() {
  let loudest = 0;
  let sound = 0;
  let quiet = 0;
  let ticks = 0;
  return (level: number) => {
    ticks += 1;
    loudest = Math.max(loudest, level);
    if (level > Math.max(36, loudest * 0.35)) {
      sound += 1;
      quiet = 0;
    } else if (sound >= 3) quiet += 1;
    return quiet >= 16 || ticks >= 160;
  };
}

/** "Sean." → "sean": as it would stand in the middle of a sentence. */
const plain = (text: string) => text.replace(/^[\p{P}\s]+|[\p{P}\s]+$/gu, "").toLowerCase();

const nothing: Problem = {
  kind: "unknown",
  message: "Talx heard nothing. Try again, a little closer to the microphone.",
  action: null,
};
const busy: Problem = { kind: "unknown", message: "Finish the other recording first.", action: null };

/** Records one word three times and tells what Talx makes of it. Nothing is kept. */
export function useSayIt(onHeard: (heard: string[]) => void) {
  const client = useQueryClient();
  const [saying, setSaying] = useState<Saying>({ step: "idle" });
  const run = useRef<Run | null>(null);
  const report = useRef(onHeard);
  report.current = onHeard;

  const fail = useCallback((problem: Problem) => {
    run.current = null;
    setSaying({ step: "failed", problem });
  }, []);

  const listen = useCallback(() => {
    const now = run.current;
    if (!now) return;
    now.begun = false;
    now.isOver = wordEnd();
    setSaying({ step: "listening", time: now.texts.length + 1 });
    call("start_dictation", { mode: "practice", noteId: null }).catch((error) => fail(asProblem(error)));
  }, [fail]);

  const finish = useCallback(() => {
    const now = run.current;
    run.current = null;
    if (!now) return;
    const said = now.texts.map(plain).filter(Boolean);
    if (!said.length) return setSaying({ step: "failed", problem: nothing });
    const heard = together(now.word, said).filter((one) => one !== now.word.toLowerCase());
    setSaying({ step: "done", heard, count: said.length });
    report.current(heard);
  }, []);

  useEffect(() => {
    const follow = (session: SessionState) => {
      const now = run.current;
      if (!now) return;
      if (isListening(session)) now.begun = session.mode === "practice";
      if (!now.begun) return;
      if (isWriting(session)) setSaying({ step: "writing", time: now.texts.length + 1 });
      else if (session.phase === "written" || session.phase === "copied") {
        now.texts.push(session.live?.settled ?? "");
        if (now.texts.length < TIMES) listen();
        else finish();
      } else if (session.phase === "nothingHeard") fail(nothing);
      else if (session.phase === "failed") fail(session.problem ?? asProblem(null));
      else if (session.phase === "idle" || session.phase === "cancelled") {
        run.current = null;
        setSaying({ step: "idle" });
      }
    };
    const stops = [
      on("session", follow),
      on("level", (level) => {
        const now = run.current;
        if (!now?.begun || !now.isOver(level)) return;
        now.isOver = () => false;
        call("stop_dictation").catch((error) => fail(asProblem(error)));
      }),
    ];
    return () => {
      for (const stop of stops) stop();
      if (run.current) void call("cancel_dictation");
      run.current = null;
    };
  }, [listen, finish, fail]);

  const say = useCallback(
    (word: string) => {
      const other = client.getQueryData<SessionState>(keys.session);
      if (other && (isListening(other) || isWriting(other))) return fail(busy);
      run.current = { word, texts: [], begun: false, isOver: () => false };
      listen();
    },
    [client, fail, listen],
  );
  const stop = useCallback(() => {
    run.current = null;
    setSaying({ step: "idle" });
    void call("cancel_dictation");
  }, []);
  const forget = useCallback(() => setSaying({ step: "idle" }), []);
  return useMemo(() => ({ saying, say, stop, forget }), [saying, say, stop, forget]);
}
