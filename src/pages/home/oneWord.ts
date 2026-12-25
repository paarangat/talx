const bare = (word: string) => word.replace(/^\p{P}+|\p{P}+$/gu, "");

/**
 * The one name or term somebody corrected by hand, or null. Only words with a capital or a digit
 * count: writing "great" for "good" is a change of mind, not a word Talx misheard.
 */
export function oneWord(before: string, after: string): { heard: string; word: string } | null {
  const old = before.split(/\s+/);
  const now = after.split(/\s+/);
  if (old.length !== now.length) return null;
  const changed = now.flatMap((word, i) =>
    word === old[i] ? [] : [[bare(old[i] ?? ""), bare(word)] as const],
  );
  const [first] = changed;
  if (changed.length !== 1 || !first) return null;
  const [heard, word] = first;
  return heard && heard !== word && /[\p{Lu}\d]/u.test(word) ? { heard, word } : null;
}

/** Replaces a word wherever it stands on its own, in any capitals. */
export function replaceWord(text: string, heard: string, word: string): string {
  const exact = heard.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return text.replace(new RegExp(`(?<![\\p{L}\\p{N}])${exact}(?![\\p{L}\\p{N}])`, "giu"), () => word);
}
