import type { Mark } from "../lib/bindings";
import styles from "./MarkedText.module.css";

export interface MarkedTextProps {
  marks: Mark[];
  /** False shows only what was written. */
  show: boolean;
}

/** The letters alone: "Priya," and "priya" are the same word, only dressed. */
const bare = (text: string) => text.toLowerCase().replace(/[\p{P}\s]/gu, "");

const spaceBetween = (before: string, after: string) =>
  before && after && !/\s$/.test(before) && !/^\s/.test(after) ? " " : null;

const dressedUp = (removed?: Mark, added?: Mark) =>
  removed?.kind === "removed" && added?.kind === "added" && bare(removed.text) === bare(added.text);

function Piece({ mark, previous, next }: { mark: Mark; previous?: Mark; next?: Mark }) {
  if (mark.kind === "same") return mark.text;
  if (mark.kind === "added") {
    // A new capital or comma is no news for the ear.
    const news = !dressedUp(previous, mark);
    return (
      <ins className={styles.added}>
        {news && <span className="sr">[added: </span>}
        {mark.text}
        {news && <span className="sr">]</span>}
      </ins>
    );
  }
  if (dressedUp(mark, next)) return null;
  return (
    <>
      <del className={styles.removed}>
        <span className="sr">[taken out: </span>
        {mark.text}
        <span className="sr">]</span>
      </del>
      {spaceBetween(mark.text, next?.text ?? "")}
    </>
  );
}

/** What was said and what was written in one text: struck out is gone, underlined is new. */
export function MarkedText({ marks, show }: MarkedTextProps) {
  if (!show) return marks.map((mark) => (mark.kind === "removed" ? "" : mark.text)).join("");
  return marks.map((mark, i) => (
    // biome-ignore lint/suspicious/noArrayIndexKey: a mark has no identity but its place in the text
    <Piece key={i} mark={mark} previous={marks[i - 1]} next={marks[i + 1]} />
  ));
}
