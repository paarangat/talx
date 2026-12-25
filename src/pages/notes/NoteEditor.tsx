import { useQueryClient } from "@tanstack/react-query";
import { EditorContent, useEditor } from "@tiptap/react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { Note, NoteAction, SessionState } from "../../lib/bindings";
import { dayAndTime } from "../../lib/format";
import { call } from "../../lib/ipc";
import { hasMod } from "../../lib/platform";
import { asProblem } from "../../lib/problems";
import { isListening, isWriting, keys } from "../../lib/queries";
import { Button, toast, toastProblem } from "../../ui";
import { readDraft } from "./drafts";
import { contentOf, forWriting, writtenIn } from "./extensions";
import { FormatBar } from "./FormatBar";
import { placeWords } from "./liveWords";
import styles from "./NoteEditor.module.css";
import { openOutside } from "./outside";
import { type Help, Proposal } from "./Proposal";
import { RecordBar } from "./RecordBar";
import { Recordings } from "./Recordings";
import { createSaver, type SaveState } from "./saver";
import { chooseMarkdownPlace } from "./soundFiles";
import { Toolbar } from "./Toolbar";
import text from "./text.module.css";
import { useTalk } from "./useTalk";

const SAYS: Partial<Record<SaveState, string>> = { changed: "Saving", saved: "Saved" };

interface NoteEditorProps {
  note: Note;
  /** Just made: the cursor goes to the title. */
  isNew: boolean;
  onDelete: (id: string) => Promise<void>;
}

/** One open note. From here on the text on the screen counts, not the stored one. */
export function NoteEditor({ note, isNew, onDelete }: NoteEditorProps) {
  const { id } = note;
  const client = useQueryClient();
  // Words that could not be saved last time are newer than the stored ones.
  const [draft] = useState(() => readDraft(id));
  const [title, setTitle] = useState((draft ?? note).title);
  const [saving, setSaving] = useState<SaveState>("untouched");
  const [help, setHelp] = useState<Help | null>(null);
  const titleField = useRef<HTMLTextAreaElement>(null);
  const formatBar = useRef<HTMLDivElement>(null);
  const placed = useRef(false);

  const editor = useEditor({
    extensions: forWriting,
    ...contentOf(draft ?? note),
    textDirection: "auto",
    editorProps: {
      attributes: { "aria-label": "Text", "aria-multiline": "true", spellcheck: "true" },
      handleKeyDown: (_view, { key, altKey }) => {
        const first = key === "F10" && altKey && formatBar.current?.querySelector("button");
        if (first) first.focus();
        return !!first;
      },
      handleClick: (_view, _at, event) => {
        const link = hasMod(event) && (event.target as Element).closest("a");
        if (link) openOutside(link.href);
        return !!link;
      },
    },
    onUpdate: () => saver.touch(),
    onFocus: () => {
      placed.current = true;
    },
    onBlur: () => void saver.flush(),
  });

  // What the saver reads, whenever it wants to.
  const screen = useRef({ title, editor, recordings: note.recordings });
  useEffect(() => {
    screen.current = { title, editor, recordings: note.recordings };
  });
  const [saver] = useState(() =>
    createSaver({
      id,
      read: () => ({
        title: screen.current.title.trim(),
        recordings: screen.current.recordings.map((recording) => recording.id),
        ...writtenIn(screen.current.editor),
      }),
      onState: setSaving,
      onSaved: (saved) => client.setQueryData(keys.note(id), saved),
    }),
  );

  // What was recorded for this note after the draft was kept is not in it yet.
  const missed = useRef(draft && note.recordings.filter(({ id }) => !draft.recordings.includes(id)));
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    if (missed.current) {
      const words = missed.current.map(({ transcript }) => transcript).join("\n");
      if (words) placeWords(editor, words);
      missed.current = null;
      saver.touch({ always: true });
    } else saver.begin();
    const leave = () => document.visibilityState === "hidden" && saver.leaveDraft();
    const gone = () => saver.leaveDraft();
    document.addEventListener("visibilitychange", leave);
    addEventListener("pagehide", gone);
    addEventListener("beforeunload", gone);
    return () => {
      isOpen.current = false;
      const { title, editor, recordings } = screen.current;
      const session = client.getQueryData<SessionState>(keys.session);
      const talking = session?.noteId === id && (isListening(session) || isWriting(session));
      saver.close();
      // A note nobody put anything in does not stay behind. Not when React only checks its effects.
      if (!title.trim() && editor.isEmpty && !recordings.length && !talking)
        setTimeout(() => isOpen.current || call("delete_note", { id }).catch(() => {}));
      document.removeEventListener("visibilitychange", leave);
      removeEventListener("pagehide", gone);
      removeEventListener("beforeunload", gone);
    };
  }, [saver, client, id, editor]);

  useEffect(() => {
    if (isNew) titleField.current?.focus();
  }, [isNew]);

  // A long title grows downwards. Browsers with `field-sizing` do it alone, older web views do not.
  // biome-ignore lint/correctness/useExhaustiveDependencies: measured anew for every title
  useEffect(() => {
    const field = titleField.current;
    if (!field) return;
    const measure = () => {
      field.style.height = "0";
      field.style.height = `${field.scrollHeight}px`;
    };
    measure();
    addEventListener("resize", measure);
    return () => removeEventListener("resize", measure);
  }, [title]);

  function rename(next: string) {
    screen.current.title = next;
    setTitle(next);
    saver.touch();
  }
  useTalk({ note, editor, saver, placed, onNamed: (name) => name && !title.trim() && rename(name) });

  const isBlank = () => editor.isEmpty && !title.trim();
  const titleKeys = (event: KeyboardEvent) => {
    if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
    event.preventDefault();
    editor.commands.focus("start");
  };

  async function askForHelp(action: NoteAction) {
    if (help?.state === "working") return;
    if (editor.isEmpty) return toast("There is no text in this note yet.", { kind: "problem" });
    setHelp({ action, state: "working" });
    await saver.flush();
    try {
      setHelp({ action, state: "ready", markdown: await call("act_on_note", { id, action }) });
    } catch (error) {
      setHelp({ action, state: "problem", problem: asProblem(error) });
    }
  }
  function accept(markdown: string) {
    const as = { contentType: "markdown" } as const;
    const { doc } = editor.state;
    const last = doc.lastChild;
    const end = doc.content.size;
    const free = last && !last.content.size ? end - last.nodeSize : end;
    if (help?.action === "tidy") {
      editor
        .chain()
        .setContent(markdown, { ...as, emitUpdate: true })
        .focus("start")
        .run();
      toast("Text replaced", {
        action: { label: "Undo", run: () => !editor.isDestroyed && editor.commands.undo() },
      });
    } else if (help?.action === "summarise") {
      editor.chain().insertContentAt(0, markdown, as).focus("start").run();
    } else {
      editor.chain().insertContentAt({ from: free, to: end }, markdown, as).focus("end").run();
    }
    setHelp(null);
  }

  const asMarkdown = () =>
    [title.trim() && `# ${title.trim()}`, writtenIn(editor).markdown].filter(Boolean).join("\n\n");
  async function exportNote() {
    await saver.flush();
    const path = await chooseMarkdownPlace(title);
    if (!path) return;
    await call("export_note", { id, path });
    toast("Note exported");
  }
  async function pin() {
    await call("pin_note", { id, pinned: !note.pinned });
    client.setQueryData<Note>(keys.note(id), (old) => old && { ...old, pinned: !note.pinned });
  }
  async function remove() {
    // First saved, so that Undo brings back the very last word.
    await saver.flush();
    saver.forget();
    await onDelete(id);
  }
  const record = () => void call("start_dictation", { mode: "note", noteId: id }).catch(toastProblem);

  return (
    <article className={styles.note} aria-label={title.trim() || "New note"} tabIndex={-1} id="open-note">
      <Toolbar
        editor={editor}
        pinned={note.pinned}
        busy={help?.state === "working" ? help.action : null}
        onHelp={askForHelp}
        onCopy={() =>
          isBlank()
            ? toast("There is no text in this note yet.", { kind: "problem" })
            : call("copy_text", { text: asMarkdown() }).then(() => toast("Copied"), toastProblem)
        }
        onExport={() => exportNote().catch(toastProblem)}
        onPin={() => pin().catch(toastProblem)}
        onDelete={() => remove().catch(toastProblem)}
      />
      <div className={styles.page}>
        {help && (
          <Proposal
            help={help}
            onAccept={accept}
            onDrop={() => {
              setHelp(null);
              editor.commands.focus();
            }}
          />
        )}
        <textarea
          ref={titleField}
          className={styles.title}
          aria-label="Title"
          placeholder="Title"
          dir="auto"
          rows={1}
          value={title}
          onChange={(event) => rename(event.target.value.replace(/\s*\n\s*/g, " "))}
          onKeyDown={titleKeys}
          onBlur={() => saver.flush()}
        />
        <p className={styles.when}>
          {dayAndTime(note.updatedAt)}
          {SAYS[saving] && <span className={styles.saved}>{SAYS[saving]}</span>}
        </p>
        <div role="alert">
          {(saving === "kept" || saving === "unkept") && (
            <div className={styles.unsaved}>
              <p>
                {saving === "kept"
                  ? "This note could not be saved. Your words are safe on this computer, and Talx keeps trying."
                  : "This note could not be saved. Keep this window open, Talx keeps trying."}
              </p>
              <Button onClick={() => saver.flush()}>Try now</Button>
            </div>
          )}
        </div>
        <EditorContent editor={editor} className={`${text.text} ${styles.text}`} />
        <FormatBar editor={editor} bar={formatBar} />
        <Recordings recordings={note.recordings} />
      </div>
      <RecordBar noteId={id} onRecord={record} />
    </article>
  );
}
