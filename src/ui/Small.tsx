import { type ReactNode, useCallback } from "react";
import { platform } from "../lib/platform";
import { keycaps, spokenShortcut } from "../lib/shortcut";
import { Canvas } from "./print/Canvas";
import { drawProgress } from "./print/draw";
import styles from "./Small.module.css";

/** A shortcut drawn as a key: "Alt+Space" shows "⌥ Space" on a Mac. */
export function Keys({ keys }: { keys: string }) {
  return (
    <kbd className={styles.key}>
      <span aria-hidden>{keycaps(keys, platform).join(" ")}</span>
      <span className="sr">{spokenShortcut(keys, platform)}</span>
    </kbd>
  );
}

export interface EmptyProps {
  title: ReactNode;
  children: ReactNode;
  action?: ReactNode;
}

/** What a page says while it has nothing to show: what it is for and how to begin. */
export function Empty({ title, children, action }: EmptyProps) {
  return (
    <div className={styles.empty}>
      <h2>{title}</h2>
      <div className={styles.emptyText}>{children}</div>
      {action && <div className={styles.emptyAction}>{action}</div>}
    </div>
  );
}

export interface ProgressProps {
  /** 0 to 1 */
  value: number;
  label: string;
  /** Shown beside it: "213 of 496 MB". */
  detail?: string;
  height?: number;
}

/** A made-up voice, always the same, for the line to fill with. */
const HUM = Array.from({ length: 300 }, (_, i) => {
  const phrase = Math.max(0, Math.sin(i * 0.071) + 0.55 * Math.sin(i * 0.163 + 1));
  return Math.round(
    255 * Math.min(1, phrase * (0.35 + 0.65 * Math.abs(Math.sin(i * 0.9 + Math.sin(i * 0.31))))),
  );
});

/** A download: the flat line fills with print from left to right. */
export function Progress({ value, label, detail, height = 30 }: ProgressProps) {
  const done = Math.max(0, Math.min(1, value));
  const draw = useCallback((canvas: HTMLCanvasElement) => drawProgress(canvas, HUM, done), [done]);
  return (
    <div className={styles.progress}>
      <div
        role="progressbar"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(done * 100)}
        aria-valuetext={detail}
      >
        <Canvas draw={draw} height={height} />
      </div>
      {detail && (
        <span className={styles.detail} aria-hidden>
          {detail}
        </span>
      )}
    </div>
  );
}
