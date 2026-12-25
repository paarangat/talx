import type { LiveWords } from "../lib/bindings";
import styles from "./Pill.module.css";

/** Two lines hold about 90 letters, so the rest is long out of sight. */
const KEEP = 200;
const BLOCK = 400;

/** Lets go of the beginning in large blocks, because every cut wraps the lines anew. */
const recent = (text: string) => text.slice(Math.max(0, Math.floor((text.length - KEEP) / BLOCK) * BLOCK));

/** The last two lines of what was heard. Lighter words may still change. */
export const Words = ({ live }: { live: LiveWords }) => (
  <div className={styles.words}>
    <p dir="auto">
      {recent(live.settled)} <span className={styles.moving}>{live.moving}</span>
    </p>
  </div>
);
