import { Pencil, Plus, Trash2 } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { call, type Snippet } from "../../lib/ipc";
import { keys, useSnippets } from "../../lib/queries";
import { Button, Empty, IconButton, Page, SearchField } from "../../ui";
import { focusNeighbour, Pair, Pairs, Unreadable } from "../dictionary/Pairs";
import { useListEdits } from "../dictionary/useListEdits";
import { Filled } from "./placeholders";
import { type SnippetDraft, SnippetForm } from "./SnippetForm";
import styles from "./Snippets.module.css";

const save = (snippet: Snippet) => call("save_snippet", { snippet });
const erase = (id: string) => call("delete_snippet", { id });
const COLUMNS = ["Say", "Get", "Used"];
const BLANK: SnippetDraft = { say: "", write: "" };
/** Fewer than this are seen at a glance. */
const MANY = 8;

const contains = (snippet: Snippet, text: string) =>
  `${snippet.say}\n${snippet.write}`.toLowerCase().includes(text.trim().toLowerCase());

function Example() {
  return (
    <figure className={styles.example}>
      <figcaption className="quiet small">For example</figcaption>
      <strong>“my address”</strong>
      <span>{"Flat 4, 18 Harbour Row\nWhitby YO21 3PU"}</span>
    </figure>
  );
}

export default function Snippets() {
  const { data, error, refetch } = useSnippets();
  const { keep, remove } = useListEdits<Snippet>(keys.snippets, save, erase);
  const [search, setSearch] = useState("");
  /** The id of the snippet being changed, or "new". */
  const [editing, setEditing] = useState<string | null>(null);
  const [fresh, setFresh] = useState<string | null>(null);
  const draft = useRef(BLANK);
  const addButton = useRef<HTMLButtonElement>(null);

  const snippets = useMemo(() => [...(data ?? [])].sort((a, b) => b.createdAt - a.createdAt), [data]);
  const found = snippets.filter((snippet) => contains(snippet, search));

  const close = (id?: string) => {
    flushSync(() => setEditing(null));
    (id ? document.getElementById(`edit-${id}`) : addButton.current)?.focus();
  };
  const add = async (next: SnippetDraft) => {
    const saved = await keep({ ...next, id: "", uses: 0, createdAt: Date.now() });
    draft.current = BLANK;
    setSearch("");
    setFresh(saved.id);
    close();
  };

  const addSnippet = (
    <Button ref={addButton} kind="primary" icon={Plus} onClick={() => setEditing("new")}>
      Add snippet
    </Button>
  );
  const nothingYet = data && snippets.length === 0;
  return (
    <Page title="Snippets" lead="Say a few words, get the whole text.">
      {error && <Unreadable error={error} onRetry={refetch} />}
      {editing === "new" && (
        <SnippetForm
          snippets={snippets}
          start={draft.current}
          onSave={add}
          onLeave={(left) => {
            draft.current = left;
            close();
          }}
        />
      )}
      {nothingYet && editing !== "new" && (
        <Empty title="Tired of saying your address?" action={addSnippet}>
          Give it a short name. When you say “my address”, Talx writes the whole thing.
          <Example />
        </Empty>
      )}
      {snippets.length > 0 && editing !== "new" && (
        <div className={styles.tools}>
          {addSnippet}
          {snippets.length > MANY && (
            <SearchField label="Find a snippet" value={search} onChange={setSearch} className={styles.find} />
          )}
        </div>
      )}
      <p role="status" className={search && !found.length ? styles.none : "sr"}>
        {search && !found.length && `No snippet with “${search.trim()}”.`}
      </p>
      {found.length > 0 && (
        <Pairs label="Your snippets" columns={COLUMNS} items={found}>
          {(snippet) =>
            snippet.id === editing ? (
              <li key={snippet.id}>
                <SnippetForm
                  snippets={snippets}
                  snippet={snippet}
                  start={snippet}
                  onSave={async (next) => {
                    await keep({ ...snippet, ...next });
                    close(snippet.id);
                  }}
                  onLeave={() => close(snippet.id)}
                />
              </li>
            ) : (
              <Pair
                key={snippet.id}
                tall
                fresh={snippet.id === fresh}
                first={<span dir="auto">{snippet.say}</span>}
                second={<Filled text={snippet.write} clamp />}
                uses={snippet.uses}
                actions={
                  <>
                    <IconButton
                      id={`edit-${snippet.id}`}
                      icon={Pencil}
                      label={`Edit ${snippet.say}`}
                      onClick={() => setEditing(snippet.id)}
                    />
                    <IconButton
                      data-delete
                      icon={Trash2}
                      label={`Delete ${snippet.say}`}
                      onClick={(event) => {
                        focusNeighbour(event.currentTarget, () => addButton.current);
                        void remove(snippet, `“${snippet.say}”`);
                      }}
                    />
                  </>
                }
              />
            )
          }
        </Pairs>
      )}
    </Page>
  );
}
