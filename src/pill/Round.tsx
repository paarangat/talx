import type { ReactNode } from "react";
import { cx } from "../ui/cx";
import styles from "./Pill.module.css";

interface RoundProps {
  /** Its name for screen readers, and what appears when the mouse rests on it. */
  label: string;
  onClick: () => void;
  /** Ends live voice: the only filled one. */
  stop?: boolean;
  children: ReactNode;
}

/** A round button with an icon. The kit's own brings a tooltip that would not fit in this window. */
export const Round = ({ label, onClick, stop, children }: RoundProps) => (
  <button
    type="button"
    className={cx(styles.round, stop && styles.stop)}
    aria-label={label}
    title={label}
    onClick={onClick}
  >
    {children}
  </button>
);
