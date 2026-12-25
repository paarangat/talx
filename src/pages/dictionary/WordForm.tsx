import { Mic, Square } from "lucide-react";
import { type FormEvent, type KeyboardEvent, useRef, useState } from "react";
import type { Word } from "../../lib/ipc";
import { asProblem } from "../../lib/problems";
import { Button, cx, TextField } from "../../ui";
import styles from "./Dictionary.module.css";
import { intoView } from "./Pairs";
import { SayStatus } from "./SayStatus";
import { useSayIt } from "./useSayIt";
import { judge, parseHeard, together, type WordDraft } from "./words";

interface WordFormProps {
  /** Every word there is, to notice the same one twice. */
  words: Word[];
  /** The word being changed. Without it the form adds. */
  word?: Word;
  /** What to start with, such as a search that found nothing. */
  start?: string;
  /** Rejects with a `Problem`. */
  onSave: (draft: WordDraft, known?: Word) => Promise<unknown>;
  /** Only while changing a word: puts the row back. */
  onLeave?: () => void;
}

type Wrong = { field: "word" | "heard"; message: string } | null;

/** A word and what Talx hears instead, in one line. It adds words and changes them in place. */
export function WordForm({ words, word, start, onSave, onLeave }: WordFormProps) {
  const [text, setText] = useState(word?.word ?? start ?? "");
  const [heard, setHeard] = useState(word?.heard.join(", ") ?? "");
  const [wrong, setWrong] = useState<Wrong>(null);
  const first = useRef<HTMLInputElement>(null);
  const second = useRef<HTMLInputElement>(null);
  const name = text.trim();
  const { saying, say, stop, forget } = useSayIt((found) => {
    setHeard((now) => together(name, parseHeard(now, name), found).join(", "));
    setWrong(null);
    second.current?.focus();
  });
  const talking = saying.step === "listening" || saying.step === "writing";

  const refuse = (field: "word" | "heard", message: string) => {
    setWrong({ field, message });
    (field === "word" ? first : second).current?.focus();
  };

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (!name) return refuse("word", "Write the word first.");
    if (talking) stop();
    const draft = { word: name, heard: parseHeard(heard, name) };
    const verdict = judge(words, draft, word?.id);
    if (verdict.kind === "clash") return refuse(verdict.field, verdict.message);
    try {
      await onSave(draft, verdict.kind === "more" ? verdict.known : undefined);
      if (word) return;
      setText("");
      setHeard("");
      setWrong(null);
      forget();
      first.current?.focus();
    } catch (error) {
      refuse("word", asProblem(error).message);
    }
  };

  const leaveOnEscape = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    if (talking) stop();
    else if (onLeave) onLeave();
    else return;
    event.stopPropagation();
  };

  return (
    <form
      ref={word && intoView}
      className={cx(styles.form, word && styles.inRow)}
      aria-label={word ? `Edit ${word.word}` : "Add a word"}
      onSubmit={submit}
      onKeyDown={leaveOnEscape}
    >
      <div className={styles.fields}>
        <TextField
          ref={first}
          label="Word or name"
          placeholder="e.g. Priya"
          spellCheck={false}
          autoFocus={Boolean(word)}
          value={text}
          error={wrong?.field === "word" ? wrong.message : null}
          onChange={(next) => {
            setText(next);
            setWrong(null);
            if (saying.step === "done" || saying.step === "failed") forget();
          }}
        />
        <TextField
          ref={second}
          label="Sounds like (optional)"
          placeholder="e.g. pria, prier"
          spellCheck={false}
          value={heard}
          error={wrong?.field === "heard" ? wrong.message : null}
          onChange={(next) => {
            setHeard(next);
            setWrong(null);
          }}
        />
        <Button
          className={styles.beside}
          icon={talking ? Square : Mic}
          onClick={() => {
            if (talking) stop();
            else if (name) say(name);
            else refuse("word", "Write the word first, then say it.");
          }}
        >
          {talking ? "Stop" : "Say it"}
        </Button>
        <div className={cx(styles.beside, styles.save)}>
          <Button type="submit" kind={word ? "plain" : "primary"}>
            {word ? "Save" : "Add"}
          </Button>
          {onLeave && (
            <Button kind="quiet" onClick={onLeave}>
              Cancel
            </Button>
          )}
        </div>
      </div>
      {(!word || saying.step !== "idle") && <SayStatus saying={saying} word={name} />}
    </form>
  );
}
