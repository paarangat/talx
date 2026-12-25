import { useCallback, useDeferredValue, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { plural } from "../../lib/format";
import { call, type Word } from "../../lib/ipc";
import { keys, useWords } from "../../lib/queries";
import { Button, Empty, Page, SearchField, toast } from "../../ui";
import styles from "./Dictionary.module.css";
import { ExportButton, ImportButton, ImportResult, useImport } from "./ListFile";
import { Pairs, Unreadable } from "./Pairs";
import { useListEdits } from "./useListEdits";
import { WordForm } from "./WordForm";
import { editButton, WordRow } from "./WordRow";
import { findWords, together, type WordDraft } from "./words";

const save = (word: Word) => call("save_word", { word });
const erase = (id: string) => call("delete_word", { id });
const COLUMNS = ["Word", "Sounds like", "Used"];

export default function Dictionary() {
  const { data, error, refetch } = useWords();
  const { keep, remove } = useListEdits<Word>(keys.words, save, erase);
  const file = useImport();
  const [search, setSearch] = useState("");
  const [editing, setEditing] = useState<string | null>(null);
  const [fresh, setFresh] = useState<string | null>(null);
  // A new key empties the form at the top, or fills it from a search that found nothing.
  const [start, setStart] = useState({ key: 0, word: "" });
  const top = useRef<HTMLDivElement>(null);

  const words = useMemo(() => [...(data ?? [])].sort((a, b) => b.createdAt - a.createdAt), [data]);
  const wanted = useDeferredValue(search);
  const found = useMemo(() => findWords(words, wanted), [words, wanted]);

  const home = useCallback(() => top.current?.querySelector("input") ?? null, []);
  const edit = useCallback((word: Word) => setEditing(word.id), []);
  const drop = useCallback((word: Word) => void remove(word, `“${word.word}”`), [remove]);
  const leave = (id: string) => {
    flushSync(() => setEditing(null));
    editButton(id)?.focus();
  };

  const add = async (draft: WordDraft, known?: Word) => {
    const saved = await keep(
      known
        ? { ...known, heard: together(known.word, known.heard, draft.heard) }
        : { ...draft, id: "", learned: false, uses: 0, createdAt: Date.now() },
    );
    setSearch("");
    setFresh(saved.id);
    if (known) toast(`“${saved.word}” was there already. It now knows ${saved.heard.join(", ")}.`);
  };

  const importing = <ImportButton busy={file.busy} onClick={file.start} />;
  return (
    <Page title="Dictionary" lead="Names and words Talx should spell your way.">
      <div ref={top}>
        <WordForm key={start.key} words={words} start={start.word} onSave={add} />
      </div>
      {error && <Unreadable error={error} onRetry={refetch} />}
      {data && words.length > 0 && (
        <div className={styles.tools}>
          <SearchField label="Find a word" value={search} onChange={setSearch} className={styles.find} />
          {importing}
          <ExportButton />
        </div>
      )}
      <ImportResult report={file.report} onClose={file.close} />
      <p role="status" className="sr">
        {wanted && plural(found.length, "word found", "words found")}
      </p>
      {data && words.length === 0 && (
        <Empty title="Does Talx misspell a name?" action={importing}>
          Add it once here and it will be right from then on. You can also teach a word from any dictation, or
          bring a list from Wispr Flow or a CSV file.
        </Empty>
      )}
      {found.length > 0 && (
        <Pairs label="Your words" columns={COLUMNS} items={found}>
          {(word) =>
            word.id === editing ? (
              <li key={word.id}>
                <WordForm
                  words={words}
                  word={word}
                  onSave={async (draft) => {
                    await keep({ ...word, ...draft });
                    leave(word.id);
                  }}
                  onLeave={() => leave(word.id)}
                />
              </li>
            ) : (
              <WordRow
                key={word.id}
                word={word}
                fresh={word.id === fresh}
                onEdit={edit}
                onDelete={drop}
                home={home}
              />
            )
          }
        </Pairs>
      )}
      {wanted && words.length > 0 && found.length === 0 && (
        <div className={styles.none}>
          <p>No word like “{wanted}”.</p>
          <Button
            onClick={() => {
              flushSync(() => {
                setStart(({ key }) => ({ key: key + 1, word: wanted.trim() }));
                setSearch("");
              });
              home()?.focus();
            }}
          >
            Add “{wanted.trim()}”
          </Button>
        </div>
      )}
    </Page>
  );
}
