import { AudioLines, Mic, PenLine } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../../lib/ipc";
import { hasMod } from "../../lib/platform";
import { asProblem } from "../../lib/problems";
import { useNotes } from "../../lib/queries";
import { go, hasNavigated, usePath } from "../../lib/router";
import { Button, cx, Empty, Page, Progress, toast, toastProblem } from "../../ui";
import { neighbour } from "./lines";
import { NoteList } from "./NoteList";
import { NotePane } from "./NotePane";
import styles from "./Notes.module.css";
import { chooseSoundFile, readSoundFile, useReading, useSoundDrop } from "./soundFiles";
import { NARROW, useMedia } from "./useMedia";

/** Before the first note: what notes are for, and the three ways to begin one. */
function NoNotes(does: { onRecord: () => void; onCreate: () => void; onOpenFile: () => void }) {
  const reading = useReading();
  const actions = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // After the last note was deleted the focus has nowhere else to go.
    if (hasNavigated() && document.activeElement === document.body)
      actions.current?.querySelector("button")?.focus();
  }, []);
  return (
    <Empty
      title="Think out loud, keep the words."
      action={
        <div ref={actions} className={styles.begin}>
          <Button kind="primary" icon={Mic} onClick={does.onRecord}>
            Record a note
          </Button>
          <Button kind="quiet" icon={PenLine} onClick={does.onCreate}>
            Write a note
          </Button>
          <Button kind="quiet" icon={AudioLines} onClick={does.onOpenFile}>
            Open a sound file
          </Button>
        </div>
      }
    >
      {reading ? (
        <Progress value={reading.done} label={`Listening to ${reading.name}`} />
      ) : (
        "Press Record and talk for as long as you like. Talx can tidy it up or find the to-dos afterwards."
      )}
    </Empty>
  );
}

/** "notes" is the list, "notes/<id>" one note. A wide window shows both, a narrow one either. */
export default function Notes() {
  const id = usePath().split("/")[1] || null;
  const narrow = useMedia(NARROW);
  const [text, setText] = useState("");
  const { data: notes, error, refetch } = useNotes(text);
  const [focusOn, setFocusOn] = useState<{ id: string } | null>(null);
  const [made, setMade] = useState<string | null>(null);
  const over = useSoundDrop();

  const first = notes?.[0]?.id;
  useEffect(() => {
    if (!narrow && !id && first) go(`notes/${first}`, { replace: true });
  }, [narrow, id, first]);

  // A narrow window replaces the list with the note and back. The focus goes along.
  const shown = useRef(id);
  useEffect(() => {
    const before = shown.current;
    shown.current = id;
    if (!narrow || before === id || document.activeElement !== document.body) return;
    if (id) document.getElementById("open-note")?.focus();
    else if (before) setFocusOn({ id: before });
  }, [narrow, id]);

  const create = useCallback(async () => {
    const note = await call("create_note");
    setText("");
    setMade(note.id);
    go(`notes/${note.id}`);
    return note.id;
  }, []);
  const write = useCallback(() => void create().catch(toastProblem), [create]);
  const record = () =>
    void create()
      .then((noteId) => call("start_dictation", { mode: "note", noteId }))
      .catch(toastProblem);
  const openFile = () =>
    void chooseSoundFile()
      .then((path) => (path ? readSoundFile(path) : undefined))
      .catch(toastProblem);

  useEffect(() => {
    const keys = (event: globalThis.KeyboardEvent) => {
      if (!hasMod(event) || event.shiftKey || event.altKey || event.key.toLowerCase() !== "n") return;
      event.preventDefault();
      write();
    };
    addEventListener("keydown", keys);
    return () => removeEventListener("keydown", keys);
  }, [write]);

  async function remove(gone: string) {
    const next = neighbour(notes ?? [], gone);
    await call("delete_note", { id: gone });
    go(next && !narrow ? `notes/${next}` : "notes");
    if (next) setFocusOn({ id: next });
    const undo = () =>
      void call("restore_note", { id: gone })
        .then(() => go(`notes/${gone}`))
        .catch(toastProblem);
    toast("Note deleted", { action: { label: "Undo", run: undo } });
  }

  const single = narrow && !!id;
  const nothing = notes?.length === 0 && !text && !id;
  return (
    <div className={cx(styles.notes, single && styles.single)}>
      <Page title="Notes" back={single ? { label: "All notes", to: "notes" } : undefined}>
        {nothing && (
          <div className={styles.nothing} data-fill>
            <NoNotes onRecord={record} onCreate={write} onOpenFile={openFile} />
          </div>
        )}
        {error && !notes && (
          <div role="alert" className={styles.problem}>
            <p>{asProblem(error).message}</p>
            <Button onClick={() => refetch()}>Try again</Button>
          </div>
        )}
        {notes && !nothing && (
          <div className={styles.split} data-fill>
            {!single && (
              <NoteList
                notes={notes}
                current={id}
                text={text}
                onText={setText}
                onCreate={write}
                onOpenFile={openFile}
                follow={!narrow}
                focusOn={focusOn}
              />
            )}
            {id && <NotePane key={id} id={id} isNew={id === made} onDelete={remove} />}
          </div>
        )}
      </Page>
      {over && <p className={styles.over}>Drop a sound file to make a note of it</p>}
    </div>
  );
}
