import type { Dictation } from "../../lib/bindings";
import { time } from "../../lib/format";
import { call } from "../../lib/ipc";
import { useDictationChange } from "../../lib/queries";
import { link } from "../../lib/router";
import { Button, CopyButton, cx, toastProblem } from "../../ui";
import styles from "./Home.module.css";

export const rowId = (id: string) => `said-${id}`;

/** What stands in for the text while there is none. */
export const unwritten = ({ status, problem }: Dictation) =>
  problem?.message ??
  (status === "pending"
    ? "Not written yet. Your recording is safe."
    : "Nothing was written. Your recording is safe.");

export function useTryAgain() {
  return useDictationChange((id: string) => call("retry_dictation", { id }));
}

export function SaidRow({ said, fresh }: { said: Dictation; fresh: boolean }) {
  const { id, createdAt, app, text, status } = said;
  const again = useTryAgain();
  const written = status === "done";
  return (
    <li className={cx(styles.row, fresh && styles.fresh, !written && styles.open)}>
      <div className={styles.meta}>
        <time dateTime={new Date(createdAt).toISOString()}>{time(createdAt)}</time>
        {app && <small>{app.name}</small>}
      </div>
      <a id={rowId(id)} className={cx(styles.text, !written && "quiet")} dir="auto" {...link(`home/${id}`)}>
        {written ? text : unwritten(said)}
      </a>
      <div className={styles.act}>
        {written ? (
          <CopyButton text={text} aria-describedby={rowId(id)} />
        ) : (
          <Button busy={again.isPending} onClick={() => again.mutate(id, { onError: toastProblem })}>
            Try again
          </Button>
        )}
      </div>
    </li>
  );
}
