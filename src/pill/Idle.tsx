import { useEffect, useState } from "react";
import { call } from "../lib/ipc";
import { useSettings } from "../lib/queries";
import { Canvas } from "../ui/print/Canvas";
import { drawFlat } from "../ui/print/draw";
import { Keys } from "../ui/Small";
import styles from "./Pill.module.css";

/** Long enough that a mouse on its way somewhere else does not open the hint. */
const HOVER_MS = 120;

export const startTalking = () =>
  call("start_dictation", { mode: "handsFree", noteId: null }).catch(() => {});

/** A quiet line. Pointing at it says how to talk, pressing it starts. */
export function Idle() {
  const { dictate } = useSettings().settings.shortcuts;
  const [near, setNear] = useState(false);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!near) return setOpen(false);
    const timer = setTimeout(() => setOpen(true), HOVER_MS);
    return () => clearTimeout(timer);
  }, [near]);
  return (
    <button
      type="button"
      className={styles.idle}
      onClick={startTalking}
      onPointerEnter={() => setNear(true)}
      onPointerLeave={() => setNear(false)}
      onFocus={() => setNear(true)}
      onBlur={() => setNear(false)}
    >
      <span className="sr">Start talking. </span>
      {open ? (
        <span className={styles.hint}>
          {dictate ? (
            <>
              Hold <Keys keys={dictate} /> or click to talk
            </>
          ) : (
            "Click to talk"
          )}
        </span>
      ) : (
        <Canvas draw={drawFlat} className={styles.line} />
      )}
    </button>
  );
}
