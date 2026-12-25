import { AudioLines, Plus } from "lucide-react";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import type { NoteSummary } from "../../lib/bindings";
import { dayAndTime, plural, time } from "../../lib/format";
import { isListening, useSession } from "../../lib/queries";
import { go, link } from "../../lib/router";
import { Button, Print, Progress, SearchField } from "../../ui";
import { type Line, linesOf, nameOf } from "./lines";
import styles from "./NoteList.module.css";
import { useReading } from "./soundFiles";

const EXTRA = 400; // px drawn above and below what can be seen

/** The part of the list that is in view, in px from its top. Works in whatever it scrolls. */
function useView() {
  const list = useRef<HTMLUListElement>(null);
  const [from, setFrom] = useState(0);
  const [size, setSize] = useState({ view: innerHeight, rem: 16 });
  useEffect(() => {
    const look = () => {
      const top = list.current?.getBoundingClientRect().top ?? 0;
      // In steps, so that not every pixel of scrolling draws the list again.
      setFrom(Math.max(0, Math.floor(-top / 100) * 100));
    };
    const measure = () => {
      const rem = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
      setSize({ view: innerHeight, rem });
      look();
    };
    measure();
    addEventListener("scroll", look, { capture: true, passive: true });
    addEventListener("resize", measure);
    return () => {
      removeEventListener("scroll", look, { capture: true });
      removeEventListener("resize", measure);
    };
  }, []);
  const sees = ({ top }: Line) => top * size.rem > from - EXTRA && top * size.rem < from + size.view + EXTRA;
  return { list, sees };
}

function Row({ note, live }: { note: NoteSummary; live: boolean }) {
  return (
    <>
      <span className={styles.name} dir="auto">
        {nameOf(note)}
      </span>
      <span className={styles.hint}>
        {live ? (
          <span className={styles.live}>Listening</span>
        ) : (
          <span>{note.pinned ? dayAndTime(note.updatedAt) : time(note.updatedAt)}</span>
        )}
        {note.levels.length > 0 && <Print levels={note.levels} height={16} className={styles.print} />}
      </span>
    </>
  );
}

interface NoteListProps {
  notes: NoteSummary[];
  /** The open one. */
  current: string | null;
  text: string;
  onText: (text: string) => void;
  onCreate: () => void;
  onOpenFile: () => void;
  /** Beside an open note the arrow keys also open the note they reach. */
  follow: boolean;
  /** Puts the focus on this note, for example after its neighbour was deleted. */
  focusOn: { id: string } | null;
}

export function NoteList(props: NoteListProps) {
  const { notes, current, text, onText, onCreate, onOpenFile, follow, focusOn } = props;
  const { lines, height } = useMemo(() => linesOf(notes), [notes]);
  const { list, sees } = useView();
  const session = useSession();
  const reading = useReading();

  // The whole list is one stop for Tab; the arrow keys move inside it.
  const [reached, setReached] = useState<string | null>(null);
  const has = (id: string | null) => id !== null && notes.some((note) => note.id === id);
  const stop = has(reached) ? reached : has(current) ? current : (notes[0]?.id ?? null);
  const wanted = useRef<string | null>(null);
  const move = (id: string | undefined) => {
    if (!id) return;
    wanted.current = id;
    setReached(id);
    if (follow) go(`notes/${id}`, { replace: true });
  };
  useEffect(() => {
    if (!focusOn) return;
    wanted.current = focusOn.id;
    setReached(focusOn.id);
  }, [focusOn]);
  useEffect(() => {
    const row = wanted.current && document.getElementById(`note-${wanted.current}`);
    if (!row) return;
    wanted.current = null;
    row.focus({ preventScroll: true });
    row.scrollIntoView({ block: "nearest" });
  });
  useEffect(() => {
    if (current) document.getElementById(`note-${current}`)?.scrollIntoView({ block: "nearest" });
  }, [current]);

  const keys = (event: KeyboardEvent) => {
    const at = notes.findIndex((note) => note.id === stop);
    const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: notes.length - 1 }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    move(notes[to]?.id);
  };
  const intoList = (event: KeyboardEvent) => {
    if (event.key !== "ArrowDown") return;
    event.preventDefault();
    move(notes[0]?.id);
  };

  return (
    <nav className={styles.rail} aria-label="Notes">
      <div className={styles.top}>
        <Button icon={Plus} className={styles.create} onClick={onCreate}>
          New note
        </Button>
        {/* biome-ignore lint/a11y/noStaticElementInteractions: the arrow leads from the field to the list */}
        <div onKeyDown={intoList}>
          <SearchField label="Search notes" value={text} onChange={onText} />
        </div>
      </div>
      <p role="status" className={text && !notes.length ? styles.none : "sr"}>
        {text && (notes.length ? `${plural(notes.length, "note")} found` : "No note has these words.")}
      </p>
      <div className={styles.scroll}>
        <ul ref={list} className={styles.list} style={{ height: `${height}rem` }} onKeyDown={keys}>
          {lines.map((line) => {
            const style = { top: `${line.top}rem` };
            if (line.kind === "day")
              return (
                sees(line) && (
                  <li key={line.label} className={styles.day} style={style}>
                    <h2>{line.label}</h2>
                  </li>
                )
              );
            const { note, place } = line;
            const { id } = note;
            const to = link(`notes/${id}`);
            if (id !== stop && id !== current && !sees(line)) return null;
            return (
              <li key={id} style={style} aria-setsize={notes.length} aria-posinset={place}>
                <a
                  id={`note-${id}`}
                  href={to.href}
                  onClick={to.onClick}
                  className={styles.item}
                  aria-current={id === current ? "page" : undefined}
                  tabIndex={id === stop ? 0 : -1}
                  onFocus={() => setReached(id)}
                >
                  <Row note={note} live={session.noteId === id && isListening(session)} />
                </a>
              </li>
            );
          })}
        </ul>
      </div>
      <div className={styles.foot}>
        {reading ? (
          <>
            <p className={styles.reading}>Listening to {reading.name}</p>
            <Progress value={reading.done} label={`Listening to ${reading.name}`} height={24} />
          </>
        ) : (
          <Button kind="quiet" icon={AudioLines} onClick={onOpenFile}>
            Open a sound file
          </Button>
        )}
      </div>
    </nav>
  );
}
