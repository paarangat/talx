import { type CSSProperties, useState } from "react";
import { call } from "../lib/ipc";
import styles from "./Pill.module.css";

/** Thrown away, but not for good: the line runs out with the time left to change your mind. */
export function Cancelled({ undoUntil }: { undoUntil: number | null }) {
  const [left] = useState(() => Math.max(0, (undoUntil ?? 0) - Date.now()));
  return (
    <div className={styles.row}>
      <span>Cancelled</span>
      <button type="button" className={styles.act} onClick={() => call("undo_cancel")}>
        Undo
      </button>
      <span className={styles.drain} style={{ "--left": `${left}ms` } as CSSProperties} aria-hidden />
    </div>
  );
}
