import { type LucideIcon, NotebookPen, Search } from "lucide-react";
import { Dialog } from "radix-ui";
import { type KeyboardEvent, useDeferredValue, useEffect, useId, useRef, useState } from "react";
import { dayAndTime } from "../lib/format";
import { useFoundDictations, useNotes } from "../lib/queries";
import { go } from "../lib/router";
import { Icon } from "../ui";
import { excerpt } from "./excerpt";
import { DEEPER, PLACES, SETTINGS } from "./navigation";
import styles from "./SearchPalette.module.css";

interface Found {
  to: string;
  text: string;
  hint?: string;
  icon?: LucideIcon;
}

const COMMON = ["notes", "dictionary", "settings"];

/** Dictations and notes with these words, and the pages of Talx. */
function useFound(words: string): { said: Found[]; places: Found[] } {
  const { data: dictations = [] } = useFoundDictations(words, words ? 6 : 4);
  const { data: notes = [] } = useNotes(words);
  const said: Found[] = dictations
    .filter(({ text }) => text)
    .map(({ id, text, createdAt }) => ({ to: `home/${id}`, text, hint: dayAndTime(createdAt) }));
  for (const { id, title, preview, updatedAt } of words ? notes.slice(0, 3) : [])
    said.push({ to: `notes/${id}`, text: title || preview, hint: dayAndTime(updatedAt), icon: NotebookPen });
  const all = [...PLACES, SETTINGS, ...DEEPER];
  const wanted = words.toLowerCase();
  const places = all
    .filter(({ to, label, also }) =>
      words ? `${label} ${also ?? ""}`.toLowerCase().includes(wanted) : COMMON.includes(to),
    )
    .map(({ to, label, icon }) => ({ to, text: label, icon }));
  return { said, places };
}

function Finder({ onClose }: { onClose: () => void }) {
  const [typed, setTyped] = useState("");
  const words = useDeferredValue(typed.trim());
  const { said, places } = useFound(words);
  const found = [...said, ...places];
  const [chosen, setChosen] = useState(0);
  const at = Math.min(chosen, found.length - 1);
  const list = useRef<HTMLDivElement>(null);
  const id = useId();
  useEffect(() => {
    list.current?.querySelector(`#${CSS.escape(`${id}-${at}`)}`)?.scrollIntoView({ block: "nearest" });
  }, [at, id]);

  const open = (one: Found | undefined) => {
    if (!one) return;
    onClose();
    go(one.to);
  };
  const keys = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step && found.length) setChosen((at + step + found.length) % found.length);
    else if (event.key === "Enter" && !event.nativeEvent.isComposing) open(found[at]);
    else return;
    event.preventDefault();
  };
  const option = (one: Found, i: number) => {
    const [before, match, after] = excerpt(one.text, words);
    return (
      // biome-ignore lint/a11y/useFocusableInteractive: the field keeps the focus and points here
      // biome-ignore lint/a11y/useKeyWithClickEvents: the field listens to the keys
      <div
        key={one.to}
        id={`${id}-${i}`}
        role="option"
        aria-selected={i === at}
        className={styles.option}
        onPointerMove={() => setChosen(i)}
        onClick={() => open(one)}
      >
        {one.icon && <Icon of={one.icon} />}
        <span dir="auto">
          {before}
          {match && <mark>{match}</mark>}
          {after}
        </span>
        {one.hint && <small>{one.hint}</small>}
      </div>
    );
  };
  const group = (label: string, all: Found[], from: number) =>
    all.length > 0 && (
      // biome-ignore lint/a11y/useSemanticElements: a group inside a listbox
      <div role="group" aria-label={label}>
        <div className={styles.group} aria-hidden>
          {label}
        </div>
        {all.map((one, i) => option(one, from + i))}
      </div>
    );
  return (
    <>
      <div className={styles.field}>
        <Icon of={Search} />
        <input
          role="combobox"
          aria-label="Search"
          aria-expanded={found.length > 0}
          aria-controls={`${id}-list`}
          aria-activedescendant={found.length ? `${id}-${at}` : undefined}
          aria-autocomplete="list"
          placeholder="Search everything you have said"
          autoComplete="off"
          spellCheck={false}
          dir="auto"
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value);
            setChosen(0);
          }}
          onKeyDown={keys}
        />
      </div>
      <div ref={list} id={`${id}-list`} role="listbox" aria-label="Results" className={styles.list}>
        {group(words ? "You said" : "Latest", said, 0)}
        {group("Go to", places, said.length)}
      </div>
      <p role="status" className={found.length ? "sr" : styles.nothing}>
        {found.length ? `${found.length} found` : "Nothing found. Try a word you remember saying."}
      </p>
    </>
  );
}

export function SearchPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  return (
    <Dialog.Root open={open} onOpenChange={(next) => !next && onClose()}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.veil}>
          <Dialog.Content className={styles.palette} aria-describedby={undefined}>
            <Dialog.Title className="sr">Search</Dialog.Title>
            <Finder onClose={onClose} />
          </Dialog.Content>
        </Dialog.Overlay>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
