import { Plus } from "lucide-react";
import { type FormEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Style } from "../../lib/ipc";
import { useStyles } from "../../lib/queries";
import { go, href, usePath } from "../../lib/router";
import { Button, ListDetail, ListItem, Page, TextField } from "../../ui";
import { Unreadable } from "../dictionary/Pairs";
import { StyleDetail } from "./StyleDetail";
import styles from "./Styles.module.css";
import { strengthOf } from "./strengths";
import { useStyleEdits } from "./useStyleEdits";

const pathOf = ({ id }: Style) => `styles/${id}`;

/** Opens a style and puts the focus on it in the list: what was pressed to get there may be gone. */
function open(style: Style) {
  const path = pathOf(style);
  const focus = () => document.querySelector<HTMLElement>(`nav a[href="${href(path)}"]`)?.focus();
  // After the page has drawn itself for the new address.
  addEventListener("hashchange", () => requestAnimationFrame(focus), { once: true });
  go(path);
}

/** "Add style" at the end of the list; pressed, it asks for the name in the same place. */
function AddStyle({ onAdd }: { onAdd: (name: string) => Promise<unknown> }) {
  const [name, setName] = useState<string | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  if (name === null)
    return (
      <Button ref={button} kind="quiet" icon={Plus} onClick={() => setName("")}>
        Add style
      </Button>
    );
  const leave = () => {
    flushSync(() => setName(null));
    button.current?.focus();
  };
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (name.trim() && (await onAdd(name.trim()))) setName(null);
  };
  return (
    <form
      className={styles.adding}
      onSubmit={submit}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        leave();
      }}
    >
      <TextField
        label="Name of the new style"
        hideLabel
        placeholder="e.g. Reports"
        autoFocus
        value={name}
        onChange={setName}
      />
      <Button type="submit">Add</Button>
      <Button kind="quiet" onClick={leave}>
        Cancel
      </Button>
    </form>
  );
}

export default function Styles() {
  const { data: all, error, refetch } = useStyles();
  const edits = useStyleEdits();
  const wanted = usePath().split("/")[1];
  const current = all?.find(({ id }) => id === wanted) ?? all?.[0];

  const add = async (name: string) => {
    const made = await edits.create({
      name,
      strength: "light",
      apps: [],
      instructions: "",
      dropFinalStop: false,
      lowerCase: false,
      pressEnter: false,
    });
    if (made) open(made);
    return made;
  };
  const remove = (style: Style) => {
    const at = all?.indexOf(style) ?? 0;
    const next = all?.[at + 1] ?? all?.[at - 1];
    void edits.remove(style, open);
    if (next) open(next);
  };

  return (
    <Page title="Styles" lead="How your words are written, app by app.">
      {error && <Unreadable error={error} onRetry={refetch} />}
      {all && current && (
        <div className={styles.whole}>
          <ListDetail
            label="Styles"
            list={
              <>
                {all.map((style) => (
                  <ListItem
                    key={style.id}
                    title={style.name}
                    hint={strengthOf(style)?.label}
                    current={style === current}
                    to={pathOf(style)}
                  />
                ))}
                <li className={styles.add}>
                  <AddStyle onAdd={add} />
                </li>
              </>
            }
          >
            <StyleDetail
              key={current.id}
              style={current}
              all={all}
              edits={edits}
              onDelete={() => remove(current)}
            />
          </ListDetail>
        </div>
      )}
    </Page>
  );
}
