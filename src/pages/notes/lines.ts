import type { NoteSummary } from "../../lib/bindings";
import { day } from "../../lib/format";

// Heights in rem, so that the list grows with the text size. The styles use the same numbers.
const DAY = 2.375;
const NOTE = 3.625;

export type Line = { top: number } & (
  | { kind: "day"; label: string }
  /** `place` counts notes only, from 1. */
  | { kind: "note"; note: NoteSummary; place: number }
);

/** Pinned notes first, then the others by day. Knowing every position, the list draws only what is in view. */
export function linesOf(notes: NoteSummary[]): { lines: Line[]; height: number } {
  const lines: Line[] = [];
  let height = 0;
  let label = "";
  notes.forEach((note, i) => {
    const under = note.pinned ? "Pinned" : day(note.updatedAt);
    if (under !== label) {
      label = under;
      lines.push({ kind: "day", label, top: height });
      height += DAY;
    }
    lines.push({ kind: "note", note, place: i + 1, top: height });
    height += NOTE;
  });
  return { lines, height };
}

/** What a note is called in lists and messages. */
export const nameOf = ({ title, preview }: { title: string; preview: string }) =>
  title.trim() || preview.trim().split("\n")[0] || "New note";

/** Where to go when this note is gone: the one after it, or else the one before. */
export function neighbour(notes: NoteSummary[], id: string): string | null {
  const at = notes.findIndex((note) => note.id === id);
  return (at < 0 ? notes[0] : (notes[at + 1] ?? notes[at - 1]))?.id ?? null;
}
