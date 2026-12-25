/**
 * The part of a text where it was found, in three pieces so that the match can stand out.
 * A line shows about 60 characters, so a late match is moved to the front.
 */
export function excerpt(text: string, found: string): [before: string, match: string, after: string] {
  const at = found ? text.toLowerCase().indexOf(found.toLowerCase()) : -1;
  if (at < 0) return [text, "", ""];
  const end = at + found.length;
  if (end < 50) return [text.slice(0, at), text.slice(at, end), text.slice(end)];
  const from = text.indexOf(" ", at - 24) + 1;
  return [`… ${text.slice(Math.min(from, at), at)}`, text.slice(at, end), text.slice(end)];
}
