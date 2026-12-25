import type { ReactNode } from "react";
import { link } from "../lib/router";
import { cx } from "./cx";
import styles from "./ListDetail.module.css";

export interface ListDetailProps {
  /** `ListItem`s. */
  list: ReactNode;
  /** Names the list for screen readers: "Your notes". */
  label: string;
  children: ReactNode;
}

/** A list on the left and the chosen thing on the right. Stacks on narrow windows. */
export function ListDetail({ list, label, children }: ListDetailProps) {
  return (
    <div className={styles.split} data-fill>
      <nav className={styles.rail} aria-label={label}>
        <ul>{list}</ul>
      </nav>
      <div className={styles.pane}>{children}</div>
    </div>
  );
}

export interface ListItemProps {
  title: ReactNode;
  hint?: ReactNode;
  current?: boolean;
  /** Where it leads, as in `go()`. Give this or `onSelect`. */
  to?: string;
  onSelect?: () => void;
  /** Something small under the hint, such as a print. */
  children?: ReactNode;
}

export function ListItem({ title, hint, current, to, onSelect, children }: ListItemProps) {
  const inside = (
    <>
      <span className={styles.name} dir="auto">
        {title}
      </span>
      {hint && (
        <span className={styles.hint} dir="auto">
          {hint}
        </span>
      )}
      {children}
    </>
  );
  const look = cx(styles.item, !hint && styles.single);
  return (
    <li>
      {to ? (
        <a className={look} aria-current={current ? "page" : undefined} {...link(to)}>
          {inside}
        </a>
      ) : (
        <button type="button" className={look} aria-current={current || undefined} onClick={onSelect}>
          {inside}
        </button>
      )}
    </li>
  );
}
