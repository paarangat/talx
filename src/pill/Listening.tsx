import { Pause, Pencil, Play, X } from "lucide-react";
import { useEffect, useState } from "react";
import type { SessionState } from "../lib/bindings";
import { clock, plural } from "../lib/format";
import { call } from "../lib/ipc";
import { voiceLevels } from "../lib/voice";
import { Icon } from "../ui/Icon";
import { LivePrint } from "../ui/print/Print";
import styles from "./Pill.module.css";
import { Round } from "./Round";
import { Words } from "./Words";

/** Counted from the sound itself, so that a pause does not count. */
const secondsHeard = () => Math.floor(voiceLevels().length / 20);

function Time() {
  const [seconds, setSeconds] = useState(secondsHeard);
  useEffect(() => {
    const timer = setInterval(() => setSeconds(secondsHeard()), 500);
    return () => clearInterval(timer);
  }, []);
  return <span className={styles.time}>{clock(seconds)}</span>;
}

const pause = (paused: boolean) => call("pause_dictation", { paused });

/** Somebody is talking. Held keys need no buttons; everything else can be stopped by hand. */
export function Listening({ session }: { session: SessionState }) {
  const { phase, mode, live, words, problem } = session;
  const held = mode === "hold" || mode === "edit";
  const goesOn = mode === "keepListening";
  const heard = Boolean(live?.settled || live?.moving);
  const note = problem?.message ?? (goesOn && !heard ? "Every pause is written. Keep talking." : null);
  return (
    <div className={styles.listening} data-held={held || undefined}>
      {heard && live ? <Words live={live} /> : note && <p className={styles.said}>{note}</p>}
      <div className={styles.controls}>
        {held ? (
          mode === "edit" && <Icon of={Pencil} className={styles.dyed} />
        ) : (
          <Round label="Cancel" onClick={() => call("cancel_dictation")}>
            <Icon of={X} />
          </Round>
        )}
        {phase === "paused" ? (
          <span className={styles.paused}>Paused</span>
        ) : (
          <span className={styles.live}>
            <LivePrint height="100%" speed={38} count={3} right={held ? 3 : 8} />
          </span>
        )}
        {!held && (goesOn && words ? <span>{plural(words, "word")}</span> : <Time />)}
        {mode === "note" &&
          (phase === "paused" ? (
            <Round label="Go on" onClick={() => pause(false)}>
              <Icon of={Play} />
            </Round>
          ) : (
            <Round label="Pause" onClick={() => pause(true)}>
              <Icon of={Pause} />
            </Round>
          ))}
        {!held && (
          <Round
            stop
            label={goesOn ? "Stop listening" : "Stop and write"}
            onClick={() => call("stop_dictation")}
          >
            <span className={styles.square} />
          </Round>
        )}
      </div>
    </div>
  );
}
