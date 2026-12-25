import type { Word } from "../../lib/ipc";

export interface WordDraft {
  word: string;
  heard: string[];
}

/** Capitals and accents aside: "sian" finds "Siân". */
const folded = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().trim();
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Joins lists of what Talx hears, each once, without the right spelling itself. */
export function together(word: string, ...lists: string[][]): string[] {
  const all: string[] = [];
  for (const one of lists.flat())
    if (one && one !== word && !all.some((known) => same(known, one))) all.push(one);
  return all;
}

/** "sean, shawn" → both of them. */
export const parseHeard = (text: string, word: string) =>
  together(
    word,
    text.split(/[,;\n]/).map((one) => one.trim()),
  );

export function findWords(words: Word[], text: string): Word[] {
  const wanted = folded(text);
  if (!wanted) return words;
  return words.filter(({ word, heard }) => [word, ...heard].some((one) => folded(one).includes(wanted)));
}

type Verdict =
  | { kind: "new" }
  /** The word is there already and only learns more ways to hear it. */
  | { kind: "more"; known: Word }
  | { kind: "clash"; field: "word" | "heard"; message: string };

/** What saving this would mean for the words already there. `id` is the word being changed. */
export function judge(words: Word[], draft: WordDraft, id?: string): Verdict {
  const others = words.filter((other) => other.id !== id);
  const twin = others.find((other) => same(other.word, draft.word));
  for (const heard of draft.heard) {
    const owner = others.find(
      (other) => other !== twin && [other.word, ...other.heard].some((one) => same(one, heard)),
    );
    if (owner)
      return { kind: "clash", field: "heard", message: `“${heard}” already turns into “${owner.word}”.` };
  }
  if (!twin) return { kind: "new" };
  const clash = (message: string): Verdict => ({ kind: "clash", field: "word", message });
  if (twin.word !== draft.word)
    return clash(`This is in your dictionary as “${twin.word}”. Change it in the list.`);
  const learnsMore = together(twin.word, twin.heard, draft.heard).length > twin.heard.length;
  return !id && learnsMore
    ? { kind: "more", known: twin }
    : clash(`“${twin.word}” is already in your dictionary.`);
}
