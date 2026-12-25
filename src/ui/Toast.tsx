import { Check, CircleAlert, X } from "lucide-react";
import { useEffect, useRef, useSyncExternalStore } from "react";
import { hasMod } from "../lib/platform";
import { asProblem, problemAction } from "../lib/problems";
import { Icon } from "./Icon";
import styles from "./Toast.module.css";

interface ToastOptions {
  /** "Undo" and the like. */
  action?: { label: string; run: () => void };
  kind?: "info" | "problem";
}
interface ToastEntry extends ToastOptions {
  id: number;
  message: string;
}

let entries: readonly ToastEntry[] = [];
let lastId = 0;
const watchers = new Set<() => void>();
function set(next: readonly ToastEntry[]) {
  entries = next;
  for (const changed of watchers) changed();
}
const dismiss = (id: number) => set(entries.filter((entry) => entry.id !== id));

/** One short sentence at the bottom of the window. The newest three stay. */
export function toast(message: string, options: ToastOptions = {}) {
  set(
    [
      ...entries.filter((entry) => entry.message !== message || entry.action),
      { id: ++lastId, message, ...options },
    ].slice(-3),
  );
}

/** For `.catch` and `onError`: says what went wrong and offers the button that fixes it. */
export function toastProblem(error: unknown) {
  const problem = asProblem(error);
  toast(problem.message, { kind: "problem", action: problemAction(problem) ?? undefined });
}

const lasts = ({ action, kind }: ToastEntry) => (action ? 10_000 : kind === "problem" ? 7_000 : 2_500);

function Message({ entry }: { entry: ToastEntry }) {
  const held = useRef(false);
  useEffect(() => {
    // Counts only while nobody is pointing at it or has the focus in it.
    let left = lasts(entry);
    const timer = setInterval(() => {
      if (!held.current) left -= 100;
      if (left <= 0) dismiss(entry.id);
    }, 100);
    return () => clearInterval(timer);
  }, [entry]);
  const hold = (on: boolean) => () => {
    held.current = on;
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: hovering only stops the clock
    <div
      className={styles.toast}
      onPointerEnter={hold(true)}
      onPointerLeave={hold(false)}
      onFocus={hold(true)}
      onBlur={hold(false)}
    >
      <Icon of={entry.kind === "problem" ? CircleAlert : Check} />
      <span>{entry.message}</span>
      {entry.action && (
        <button
          type="button"
          className={styles.action}
          onClick={() => {
            entry.action?.run();
            dismiss(entry.id);
          }}
        >
          {entry.action.label}
        </button>
      )}
      {(entry.action || entry.kind === "problem") && (
        <button type="button" className={styles.close} aria-label="Dismiss" onClick={() => dismiss(entry.id)}>
          <Icon of={X} />
        </button>
      )}
    </div>
  );
}

/** Shows the toasts. The shell has it once. Cmd or Ctrl+Z runs the newest Undo from anywhere. */
export function Toaster() {
  const all = useSyncExternalStore(
    (changed) => {
      watchers.add(changed);
      return () => watchers.delete(changed);
    },
    () => entries,
  );
  useEffect(() => {
    const undo = (event: KeyboardEvent) => {
      const typing = (event.target as Element).closest?.("input, textarea, [contenteditable='true']");
      if (typing || event.shiftKey || event.key.toLowerCase() !== "z" || !hasMod(event)) return;
      const newest = entries.findLast((entry) => entry.action);
      if (!newest) return;
      event.preventDefault();
      newest.action?.run();
      dismiss(newest.id);
    };
    addEventListener("keydown", undo);
    return () => removeEventListener("keydown", undo);
  }, []);
  const show = (kind: "info" | "problem") =>
    all
      .filter((entry) => (entry.kind ?? "info") === kind)
      .map((entry) => <Message key={entry.id} entry={entry} />);
  return (
    <section className={styles.stack} aria-label="Messages">
      <div role="status">{show("info")}</div>
      <div role="alert">{show("problem")}</div>
    </section>
  );
}
