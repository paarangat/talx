// The safety net for a note that could not be saved: a copy in the web view's own storage, which
// does not depend on the notes database. It goes as soon as the note is saved.

export interface Draft {
  title: string;
  doc: string;
  markdown: string;
  /** The recordings whose words this text already had its chance to include. */
  recordings: string[];
}

const key = (id: string) => `talx.note.${id}`;

/** False when even that is not possible, for example because the disk is full. */
export function keepDraft(id: string, draft: Draft): boolean {
  try {
    localStorage.setItem(key(id), JSON.stringify(draft));
    return true;
  } catch {
    return false;
  }
}

export function readDraft(id: string): Draft | null {
  try {
    return JSON.parse(localStorage.getItem(key(id)) ?? "null") as Draft | null;
  } catch {
    return null;
  }
}

export function dropDraft(id: string) {
  try {
    localStorage.removeItem(key(id));
  } catch {
    // Without storage there was no draft either.
  }
}
