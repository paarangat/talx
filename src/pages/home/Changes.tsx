import { useEffect, useRef } from "react";
import type { Change, ChangeReason } from "../../lib/bindings";
import { Button } from "../../ui";
import styles from "./Dictation.module.css";

const WHY: Record<ChangeReason, string> = {
  filler: "Took out filler",
  repeat: "Took out doubled words",
  correction: "You changed your mind",
  number: "Wrote a number as a figure",
  capitals: "Added capitals and punctuation",
  dictionary: "From your dictionary",
  command: "Did what you said",
  snippet: "From your snippets",
  wording: "Changed the wording",
};

const example = ({ before, after }: Change) =>
  before && after ? `${before} became ${after}` : before || after;

interface ChangesProps {
  changes: Change[];
  onPutBack: (change: Change) => void;
  /** Gets the focus when the last row is gone. */
  fallback: string;
}

/** Every reason the text differs from what was said, each with a way back. */
export function Changes({ changes, onPutBack, fallback }: ChangesProps) {
  const list = useRef<HTMLUListElement>(null);
  const pressed = useRef<number | null>(null);
  // The pressed row disappears; the focus goes to the one that takes its place.
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs when the rows change
  useEffect(() => {
    if (pressed.current === null) return;
    const buttons = list.current?.querySelectorAll("button");
    const next = buttons?.[Math.min(pressed.current, buttons.length - 1)];
    (next ?? document.getElementById(fallback))?.focus();
    pressed.current = null;
  }, [changes, fallback]);

  if (!changes.length) return <p className={styles.none}>This is what you said, word for word.</p>;
  return (
    <ul ref={list} className={styles.changes} aria-label="What changed">
      {changes.map((change, i) => (
        <li key={change.id}>
          <span>
            <b>{WHY[change.reason]}</b>
            {example(change) && (
              <>
                : <span dir="auto">{example(change)}</span>
              </>
            )}
          </span>
          <Button
            aria-label={`Put back: ${WHY[change.reason]}`}
            onClick={() => {
              pressed.current = i;
              onPutBack(change);
            }}
          >
            Put back
          </Button>
        </li>
      ))}
    </ul>
  );
}
