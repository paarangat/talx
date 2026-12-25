import { type FormEvent, type KeyboardEvent, useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { Snippet } from "../../lib/ipc";
import { hasMod, platform } from "../../lib/platform";
import { asProblem } from "../../lib/problems";
import { Button, Keys, TextArea, TextField } from "../../ui";
import { intoView } from "../dictionary/Pairs";
import { Filled, hasPlaceholder, PLACEHOLDERS } from "./placeholders";
import styles from "./Snippets.module.css";

export interface SnippetDraft {
  say: string;
  write: string;
}

interface SnippetFormProps {
  snippets: Snippet[];
  /** The snippet being changed. Without it the form adds. */
  snippet?: Snippet;
  start: SnippetDraft;
  /** Rejects with a `Problem`. */
  onSave: (draft: SnippetDraft) => Promise<unknown>;
  /** Gets what was written so far, so that a slip of the Escape key loses nothing. */
  onLeave: (draft: SnippetDraft) => void;
}

const letters = (text: string) =>
  text
    .toLowerCase()
    .replace(/[\p{P}\s]+/gu, " ")
    .trim();

export function SnippetForm({ snippets, snippet, start, onSave, onLeave }: SnippetFormProps) {
  const [say, setSay] = useState(start.say);
  const [write, setWrite] = useState(start.write);
  const [wrong, setWrong] = useState<{ field: "say" | "write"; message: string } | null>(null);
  const name = useRef<HTMLInputElement>(null);
  const text = useRef<HTMLTextAreaElement>(null);

  const refuse = (field: "say" | "write", message: string) => {
    setWrong({ field, message });
    (field === "say" ? name : text).current?.focus();
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    const wanted = letters(say);
    if (!wanted) return refuse("say", "Give it a short name to say.");
    const twin = snippets.find((other) => other.id !== snippet?.id && letters(other.say) === wanted);
    if (twin) return refuse("say", `There is already a snippet called “${twin.say}”.`);
    if (!write.trim()) return refuse("write", "Write the text you want to get.");
    try {
      await onSave({ say: say.trim(), write: write.trimEnd() });
    } catch (error) {
      refuse("say", asProblem(error).message);
    }
  };

  const insert = (placeholder: string) => {
    const area = text.current;
    if (!area) return;
    const caret = area.selectionStart + placeholder.length;
    flushSync(() => {
      setWrite(write.slice(0, area.selectionStart) + placeholder + write.slice(area.selectionEnd));
      setWrong(null);
    });
    area.focus();
    area.setSelectionRange(caret, caret);
  };

  const press = (event: KeyboardEvent<HTMLFormElement>) => {
    if (event.key === "Escape") onLeave({ say, write });
    else if (event.key === "Enter" && hasMod(event)) event.currentTarget.requestSubmit();
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <form
      ref={intoView}
      className={styles.form}
      aria-label={snippet ? `Edit ${snippet.say}` : "Add a snippet"}
      onSubmit={submit}
      onKeyDown={press}
    >
      <TextField
        ref={name}
        label="Say"
        placeholder="e.g. my address"
        autoFocus
        value={say}
        error={wrong?.field === "say" ? wrong.message : null}
        onChange={(next) => {
          setSay(next);
          setWrong(null);
        }}
      />
      <div className={styles.get}>
        <TextArea
          ref={text}
          label="Get"
          rows={4}
          value={write}
          error={wrong?.field === "write" ? wrong.message : null}
          onChange={(next) => {
            setWrite(next);
            setWrong(null);
          }}
        />
        <fieldset className={styles.insert}>
          <legend className="sr">Insert into the text</legend>
          <span aria-hidden>Insert</span>
          {PLACEHOLDERS.map(({ name: placeholder, label }) => (
            <Button key={placeholder} onClick={() => insert(`{${placeholder}}`)}>
              {label}
            </Button>
          ))}
        </fieldset>
        {hasPlaceholder(write) && (
          <div className={styles.preview}>
            <div className="quiet small">You get</div>
            <Filled text={write} />
          </div>
        )}
        <div className={styles.actions}>
          <Button type="submit" kind={snippet ? "plain" : "primary"}>
            {snippet ? "Save" : "Add snippet"}
          </Button>
          <Button kind="quiet" onClick={() => onLeave({ say, write })}>
            Cancel
          </Button>
          <Keys keys={platform === "macos" ? "Cmd+Enter" : "Ctrl+Enter"} />
        </div>
      </div>
    </form>
  );
}
