import type { Note } from "../../lib/bindings";
import { call } from "../../lib/ipc";
import { type Draft, dropDraft, keepDraft } from "./drafts";

const PAUSE = 600; // ms without typing before a note is saved
const AGAIN = 5000;

/** "kept": not saved, but a draft is safe. "unkept": only this window has the words. */
export type SaveState = "untouched" | "changed" | "saved" | "kept" | "unkept";

interface Options {
  id: string;
  /** The note as it is on the screen. */
  read: () => Draft;
  onState: (state: SaveState) => void;
  onSaved: (note: Note) => void;
}

export type Saver = ReturnType<typeof createSaver>;

/** Saves one open note by itself. Nothing typed is ever only in memory for longer than a save takes. */
export function createSaver({ id, read, onState, onSaved }: Options) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let queue = Promise.resolve();
  let waiting = 0;
  let dirty = false;
  let open = true;
  /** What the database has, so that opening a note or typing a word and deleting it saves nothing. */
  let known: string | undefined;

  const print = ({ title, doc }: Draft) => JSON.stringify([title, doc]);

  async function write(draft: Draft) {
    try {
      const { title, doc, markdown } = draft;
      const note = await call("save_note", { note: { id, title, doc, markdown } });
      known = print(draft);
      dropDraft(id);
      if (!open) return;
      onSaved(note);
      onState(dirty ? "changed" : "saved");
    } catch {
      dirty = true;
      const kept = keepDraft(id, draft);
      if (!open) return;
      onState(kept ? "kept" : "unkept");
      clearTimeout(timer);
      timer = setTimeout(flush, AGAIN);
    }
  }

  /** Saves now what has changed. Settles when it is done, whether it worked or not. */
  function flush(): Promise<void> {
    clearTimeout(timer);
    if (!dirty) return queue;
    dirty = false;
    const draft = read();
    if (!waiting && print(draft) === known) {
      onState("saved");
      return queue;
    }
    waiting++;
    queue = queue.then(() => write(draft)).finally(() => waiting--);
    return queue;
  }

  return {
    flush,
    /** The note is on the screen as the database has it. */
    begin() {
      open = true;
      known ??= print(read());
    },
    /** Something changed. `always` also saves when the text is what it was when the note was opened. */
    touch({ always = false } = {}) {
      if (always) known = "";
      dirty = true;
      onState("changed");
      clearTimeout(timer);
      timer = setTimeout(flush, PAUSE);
    },
    /** The window may be gone in a moment, before a save has an answer. */
    leaveDraft() {
      if (dirty || waiting) keepDraft(id, read());
      flush();
    },
    close() {
      flush();
      open = false;
    },
    /** The note is being deleted: there is nothing left to save. */
    forget() {
      clearTimeout(timer);
      dirty = false;
      dropDraft(id);
    },
  };
}
