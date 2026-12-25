import { Check, CircleAlert, X } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";
import type { SessionState } from "../lib/bindings";
import { plural } from "../lib/format";
import { call } from "../lib/ipc";
import { platform, pretend } from "../lib/platform";
import { problemAction } from "../lib/problems";
import { Icon } from "../ui/Icon";
import { Keys } from "../ui/Small";
import { startTalking } from "./Idle";
import styles from "./Pill.module.css";
import { Round } from "./Round";

export const PASTE = platform === "macos" ? "Cmd+V" : "Ctrl+V";

/** How long a failure stays. The app itself puts every other message away. */
const FAILED_MS = 12_000;

const dismiss = () => call("dismiss_session");

export function written({ words, mode }: SessionState) {
  if (mode === "edit") return "Changed";
  if (mode === "note") return "Added to the note";
  return words ? plural(words, "word") : "Written";
}

function said(session: SessionState): ReactNode {
  switch (session.phase) {
    case "written":
      return written(session);
    case "copied":
      return (
        <>
          Copied. Press <Keys keys={PASTE} /> to paste
        </>
      );
    case "nothingHeard":
      return "No speech heard";
    default:
      return session.problem?.message ?? "Something went wrong. Try again.";
  }
}

/** The one button that helps, if there is one. */
function wayOut({ phase, problem, dictationId }: SessionState) {
  const fix = problem && problemAction(problem);
  if (fix) return fix;
  if (phase === "failed" && dictationId)
    return {
      label: "Try again",
      run: () => void call("retry_dictation", { id: dictationId }).catch(() => {}),
    };
  if (phase === "failed" || phase === "nothingHeard") return { label: "Try again", run: startTalking };
  return null;
}

/** How it ended: written, copied, nothing heard or failed. */
export function Message({ session }: { session: SessionState }) {
  const { phase, problem } = session;
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (phase !== "failed" || pretend.has("state")) return;
    let timer: ReturnType<typeof setTimeout>;
    // Whoever is reading it or reaching for the button gets more time.
    const leave = () => {
      if (row.current?.matches(":hover, :focus-within")) timer = setTimeout(leave, 2000);
      else dismiss();
    };
    timer = setTimeout(leave, FAILED_MS);
    return () => clearTimeout(timer);
  }, [phase]);
  const action = wayOut(session);
  const failed = phase === "failed";
  return (
    <div ref={row} className={styles.row}>
      {phase === "written" && <Icon of={Check} />}
      {failed && <Icon of={CircleAlert} />}
      <div className={styles.text}>
        <p>{said(session)}</p>
        {!failed && problem && <p className={styles.why}>{problem.message}</p>}
      </div>
      {action && (
        <button type="button" className={styles.act} onClick={action.run}>
          {action.label}
        </button>
      )}
      {problem && (
        <Round label="Dismiss" onClick={dismiss}>
          <Icon of={X} />
        </Round>
      )}
    </div>
  );
}
