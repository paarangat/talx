import { Mic, Pause, Play, Square } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import type { SessionState } from "../../lib/bindings";
import { clock } from "../../lib/format";
import { call } from "../../lib/ipc";
import { problemAction } from "../../lib/problems";
import { isListening, isWriting, useSession } from "../../lib/queries";
import { link } from "../../lib/router";
import { voiceLevels } from "../../lib/voice";
import { Button, LivePrint, toastProblem } from "../../ui";
import styles from "./RecordBar.module.css";

/** Counted in levels, 20 a second, because those stop during a pause. */
function Timer() {
  const [seconds, setSeconds] = useState(() => voiceLevels().length / 20);
  useEffect(() => {
    const timer = setInterval(() => setSeconds(voiceLevels().length / 20), 250);
    return () => clearInterval(timer);
  }, []);
  return (
    <span role="timer" className={styles.time}>
      {clock(seconds)}
    </span>
  );
}

const run = (command: "stop_dictation" | "undo_cancel") => () => void call(command).catch(toastProblem);

/** What there is to say about this note's recording besides the buttons. */
function about(session: SessionState): { text: string; action?: { label: string; run: () => void } | null } {
  const { phase, problem } = session;
  if (phase === "nothingHeard") return { text: "Talx heard nothing. Is the microphone muted?" };
  if (phase === "cancelled")
    return { text: "The recording was dropped.", action: { label: "Undo", run: run("undo_cancel") } };
  if (phase === "failed" && problem) return { text: problem.message, action: problemAction(problem) };
  return { text: "" };
}

const SAID = { starting: "Listening", listening: "Listening", paused: "Paused", written: "Written down" };

/** Always at the same place under the note: one big button that starts and stops. */
export function RecordBar({ noteId, onRecord }: { noteId: string; onRecord: () => void }) {
  const session = useSession();
  const taken = session.mode === "note" && (isListening(session) || isWriting(session));
  const here = session.mode === "note" && session.noteId === noteId;
  const listening = here && isListening(session);
  const writing = here && isWriting(session);

  if (taken && !here && session.noteId)
    return (
      <Bar>
        <p className={styles.about}>
          Talx is listening in another note.{" "}
          <a className="link" {...link(`notes/${session.noteId}`)}>
            Show that note
          </a>
        </p>
        <Button kind="dye" icon={Square} className={styles.big} onClick={run("stop_dictation")}>
          Stop
        </Button>
      </Bar>
    );

  const { text, action } = here ? about(session) : { text: "" };
  const paused = session.phase === "paused";
  const pause = () => void call("pause_dictation", { paused: !paused }).catch(toastProblem);
  return (
    <Bar>
      {listening && <LivePrint height={52} className={styles.trace} />}
      <p className={text ? styles.about : "sr"} role={session.phase === "failed" ? "alert" : "status"}>
        {text || (here && (writing ? "Writing it down" : SAID[session.phase as keyof typeof SAID]))}{" "}
        {action && (
          <button type="button" className="link" onClick={action.run}>
            {action.label}
          </button>
        )}
      </p>
      {listening ? <Timer /> : <span />}
      {/* The same element while recording and not, so that the focus stays on it. */}
      <Button
        kind={listening ? "dye" : "primary"}
        icon={listening ? Square : Mic}
        busy={writing}
        className={styles.big}
        onClick={listening ? run("stop_dictation") : onRecord}
      >
        {listening ? "Stop" : writing ? "Writing" : "Record"}
      </Button>
      {listening && (
        <Button kind="quiet" icon={paused ? Play : Pause} className={styles.pause} onClick={pause}>
          {paused ? "Go on" : "Pause"}
        </Button>
      )}
    </Bar>
  );
}

const Bar = ({ children }: { children: ReactNode }) => (
  <section className={styles.bar} aria-label="Recording">
    {children}
  </section>
);
