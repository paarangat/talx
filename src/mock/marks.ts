import type { Change, ChangeReason, Mark } from "../lib/bindings";

/** What was said, what was written instead, and why. A plain string was left alone. */
export type Token = string | [said: string, wrote: string, change: number];
type Reason = Pick<Change, "id" | "reason" | "before" | "after" | "count">;

export interface Tidied {
  raw: string;
  text: string;
  marks: Mark[];
  changes: Change[];
}

/** Puts tokens together the way the app would send them. */
export function tidied(tokens: Token[], changes: Reason[]): Tidied {
  const marks: Mark[] = [];
  const push = (kind: Mark["kind"], text: string, change: number | null) => {
    const last = marks.at(-1);
    if (kind === "same" && last?.kind === "same") last.text += text;
    else if (text) marks.push({ kind, text, change });
  };
  const raw: string[] = [];
  let written = false;
  for (const token of tokens) {
    const [said, wrote, change] = typeof token === "string" ? [token, token, null] : token;
    if (said) raw.push(said);
    const space = written ? " " : "";
    if (said === wrote) push("same", space + said, null);
    else if (!wrote) push("removed", space + said, change);
    else {
      push("same", space, null);
      push("removed", said, change);
      push("added", wrote, change);
    }
    written ||= Boolean(wrote);
  }
  return {
    raw: raw.join(" "),
    text: textOf(marks),
    marks,
    changes: changes.map((change) => ({ ...change })),
  };
}

export const textOf = (marks: Mark[]) =>
  marks
    .filter((mark) => mark.kind !== "removed")
    .map((mark) => mark.text)
    .join("");

const bare = (word: string) => word.toLowerCase().replace(/[.,?!:]/g, "");
const count = (n: number, reason: ChangeReason, before: string, after = ""): Reason => ({
  id: n,
  reason,
  before,
  after,
  count: 1,
});

/** A light tidy worked backwards: what somebody would have said to get this text. */
export function fromText(text: string, filler: string): Tidied {
  const tokens: Token[] = [[filler, "", 1]];
  let dressed = 0;
  for (const word of text.split(/\s+/)) {
    if (word === bare(word)) tokens.push(word);
    else {
      tokens.push([bare(word), word, 2]);
      dressed++;
    }
  }
  return tidied(tokens, [count(1, "filler", filler), { ...count(2, "capitals", ""), count: dressed }]);
}

/** Undoes one change: what was said comes back, what was written for it goes. */
export function putBack({ raw, marks, changes }: Tidied, id: number): Tidied {
  const next: Mark[] = [];
  for (const mark of marks) {
    const kept: Mark =
      mark.change === id
        ? { ...mark, kind: mark.kind === "removed" ? "same" : "removed", change: null }
        : { ...mark };
    if (mark.change === id && mark.kind === "added") continue;
    const last = next.at(-1);
    if (kept.kind === "same" && last?.kind === "same") last.text += kept.text;
    else next.push(kept);
  }
  return { raw, marks: next, text: textOf(next), changes: changes.filter((change) => change.id !== id) };
}
