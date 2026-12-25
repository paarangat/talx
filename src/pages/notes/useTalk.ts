import { useQueryClient } from "@tanstack/react-query";
import type { Editor } from "@tiptap/react";
import { type RefObject, useEffect, useRef } from "react";
import type { Note } from "../../lib/bindings";
import { call } from "../../lib/ipc";
import { isListening, isWriting, keys, useSession } from "../../lib/queries";
import { toastProblem } from "../../ui";
import { endWords, placeWords, showWords, startWords } from "./liveWords";
import type { Saver } from "./saver";

interface Talked {
  note: Note;
  editor: Editor;
  saver: Saver;
  /** True once the cursor was put somewhere in the text. */
  placed: RefObject<boolean>;
  /** Notes without a title are named after the first words said. */
  onNamed: (title: string) => void;
}

/**
 * Brings what is said into the open note. The app also adds the words to the end of the stored
 * note, for when nobody has it open. Here the text on the screen counts: it gets the words where
 * the cursor was, and saving it replaces the stored one.
 */
export function useTalk({ note, editor, saver, placed, onNamed }: Talked) {
  const client = useQueryClient();
  const session = useSession();
  const here = session.mode === "note" && session.noteId === note.id;
  const talking = here && (isListening(session) || isWriting(session));
  const written = here && session.phase === "written";
  const known = useRef(new Set(note.recordings.map(({ id }) => id)));

  useEffect(() => {
    if (talking) startWords(editor, placed.current ? editor.state.selection.to : null);
  }, [talking, editor, placed]);

  useEffect(() => {
    // Between the last word and the final text there are no live words; the old ones stay so long.
    if (talking && session.live) showWords(editor, session.live);
  }, [talking, session.live, editor]);

  const named = useRef(onNamed);
  useEffect(() => {
    named.current = onNamed;
  });
  useEffect(() => {
    if (written)
      call("get_note", { id: note.id })
        .then((stored) => {
          if (editor.isDestroyed) return;
          const fresh = stored.recordings.filter(({ id }) => !known.current.has(id));
          if (!fresh.length) return endWords(editor);
          for (const { id } of fresh) known.current.add(id);
          placeWords(editor, fresh.map(({ transcript }) => transcript).join("\n"));
          named.current(stored.title);
          client.setQueryData(keys.note(note.id), stored);
          saver.touch({ always: true });
          saver.flush();
        })
        .catch(toastProblem);
    else if (!talking) endWords(editor);
  }, [written, talking, note.id, editor, saver, client]);
}
