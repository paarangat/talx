import { type ReactNode, useCallback, useState } from "react";
import { asProblem } from "../../lib/problems";
import { Button, cx } from "../../ui";
import styles from "./Pairs.module.css";

const STEP = 100;

interface PairsProps<T> {
  label: string;
  /** What stands above the columns, in the same order as in `Pair`. */
  columns: string[];
  items: T[];
  children: (item: T) => ReactNode;
}

/** Two things side by side, many times: a word and its sound, a short name and its text. */
export function Pairs<T>({ label, columns, items, children }: PairsProps<T>) {
  // Thousands of rows at once would make every key press slow, so the list grows as you scroll.
  const [shown, setShown] = useState(STEP);
  const grow = () => setShown((count) => count + STEP);
  const more = useCallback((button: HTMLButtonElement | null) => {
    if (!button || !("IntersectionObserver" in window)) return;
    const watch = new IntersectionObserver(
      ([entry]) => entry?.isIntersecting && setShown((count) => count + STEP),
      { rootMargin: "800px" },
    );
    watch.observe(button);
    return () => watch.disconnect();
  }, []);
  return (
    <div className={styles.pairs}>
      <div className={cx(styles.pair, styles.head)} aria-hidden>
        {columns.map((column) => (
          <span key={column}>{column}</span>
        ))}
      </div>
      <ul aria-label={label}>{items.slice(0, shown).map(children)}</ul>
      {shown < items.length && (
        <Button key={shown} ref={more} kind="quiet" onClick={grow}>
          Show more
        </Button>
      )}
    </div>
  );
}

interface PairProps {
  first: ReactNode;
  second: ReactNode;
  uses: number;
  /** Two `IconButton`s. */
  actions: ReactNode;
  /** Just added: lights up once. */
  fresh?: boolean;
  /** The second column holds whole texts. */
  tall?: boolean;
}

export function Pair({ first, second, uses, actions, fresh, tall }: PairProps) {
  return (
    <li className={cx(styles.pair, styles.row, tall && styles.tall)} data-fresh={fresh || undefined}>
      <div className={styles.first}>{first}</div>
      <div className={styles.second}>{second}</div>
      <div className={styles.uses}>
        <span className="sr">Used </span>
        {uses}
        <span className="sr"> times</span>
      </div>
      <div className={styles.actions}>{actions}</div>
    </li>
  );
}

/** Before a row goes away: the focus moves to the same button of its neighbour. */
export function focusNeighbour(button: Element, otherwise: () => HTMLElement | null) {
  const row = button.closest("li");
  const neighbour = row?.nextElementSibling ?? row?.previousElementSibling;
  const same = neighbour?.querySelector<HTMLElement>("[data-delete]");
  (same ?? otherwise())?.focus();
}

/** `ref` of a form that opens in the place of a row: all of it should be in sight. */
export const intoView = (form: HTMLElement | null) => form?.scrollIntoView({ block: "nearest" });

/** The list could not be read. */
export function Unreadable({ error, onRetry }: { error: unknown; onRetry: () => void }) {
  return (
    <div className={styles.unreadable} role="alert">
      <p>{asProblem(error).message}</p>
      <Button onClick={onRetry}>Try again</Button>
    </div>
  );
}
