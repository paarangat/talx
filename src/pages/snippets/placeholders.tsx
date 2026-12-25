import { cx } from "../../ui";
import styles from "./Snippets.module.css";

/** What Talx fills in at the moment of writing. `name` is what stands between the braces. */
export const PLACEHOLDERS = [
  { name: "date", label: "Date", filled: "today’s date" },
  { name: "time", label: "Time", filled: "the time" },
  { name: "clipboard", label: "Copied text", filled: "what you copied last" },
];

const PATTERN = /\{(date|time|clipboard)\}/;
export const hasPlaceholder = (text: string) => PATTERN.test(text);

/** The text as it will be written, with a chip where Talx fills something in. */
export function Filled({ text, clamp }: { text: string; clamp?: boolean }) {
  // Splitting by a pattern with a group puts the names at the odd places.
  const parts = text.split(new RegExp(PATTERN, "g"));
  return (
    <div dir="auto" className={cx(styles.text, clamp && styles.clamp)}>
      {parts.map((part, i) =>
        i % 2 ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: a part has no identity but its place in the text
          <span key={i} className={styles.chip}>
            {PLACEHOLDERS.find(({ name }) => name === part)?.filled}
          </span>
        ) : (
          part
        ),
      )}
    </div>
  );
}
