import { EditorContent, useEditor } from "@tiptap/react";
import { type MouseEvent, useEffect, useRef } from "react";
import type { NoteAction, Problem } from "../../lib/bindings";
import { problemAction } from "../../lib/problems";
import { Button } from "../../ui";
import { forReading } from "./extensions";
import { openOutside } from "./outside";
import styles from "./Proposal.module.css";
import text from "./text.module.css";

export type Help = { action: NoteAction } & (
  | { state: "working" }
  | { state: "ready"; markdown: string }
  | { state: "problem"; problem: Problem }
);

const WORDS: Record<
  NoteAction,
  { working: string; title: string; accept: string; drop: string; none: string }
> = {
  tidy: {
    working: "Tidying up the text",
    title: "The text, tidied up",
    accept: "Replace my text",
    drop: "Keep my text",
    none: "There was nothing to tidy up.",
  },
  summarise: {
    working: "Writing a summary",
    title: "Summary",
    accept: "Add to the top",
    drop: "Do not add",
    none: "There was nothing to sum up.",
  },
  findTodos: {
    working: "Looking for to-dos",
    title: "To-dos in this note",
    accept: "Add to the end",
    drop: "Do not add",
    none: "There are no to-dos in this note.",
  },
};

function Preview({ markdown, label }: { markdown: string; label: string }) {
  const editor = useEditor({
    extensions: forReading,
    content: markdown,
    contentType: "markdown",
    editable: false,
    textDirection: "auto",
    editorProps: { attributes: { role: "document", "aria-label": label, class: "selectable" } },
  });
  const follow = (event: MouseEvent) => {
    const link = (event.target as Element).closest("a");
    if (!link) return;
    event.preventDefault();
    openOutside(link.href);
  };
  return <EditorContent editor={editor} className={text.text} onClick={follow} />;
}

interface ProposalProps {
  help: Help;
  onAccept: (markdown: string) => void;
  onDrop: () => void;
}

/** What Talx made of the note, to look at first. The note changes only when it is accepted. */
export function Proposal({ help, onAccept, onDrop }: ProposalProps) {
  const { working, title, accept, drop, none } = WORDS[help.action];
  const box = useRef<HTMLElement>(null);
  const { state } = help;
  useEffect(() => {
    if (state === "working") box.current?.scrollIntoView({ block: "nearest" });
    else box.current?.focus({ preventScroll: true });
  }, [state]);

  if (help.state === "working")
    return (
      <section ref={box} className={styles.box} aria-label={title}>
        <p role="status" className={styles.working}>
          {working}
        </p>
      </section>
    );
  if (help.state === "problem") {
    const fix = problemAction(help.problem);
    return (
      <section ref={box} tabIndex={-1} className={styles.box} aria-label={title}>
        <p role="alert">{help.problem.message}</p>
        <div className={styles.actions}>
          {fix && <Button onClick={fix.run}>{fix.label}</Button>}
          <Button kind="quiet" onClick={onDrop}>
            Close
          </Button>
        </div>
      </section>
    );
  }
  const { markdown } = help;
  if (!markdown.trim())
    return (
      <section ref={box} tabIndex={-1} className={styles.box} aria-label={title}>
        <p>{none}</p>
        <div className={styles.actions}>
          <Button onClick={onDrop}>Close</Button>
        </div>
      </section>
    );
  return (
    <section ref={box} tabIndex={-1} className={styles.box} aria-label={title}>
      <h2 className={styles.title}>{title}</h2>
      <div className={styles.preview}>
        <Preview key={markdown} markdown={markdown} label={title} />
      </div>
      <div className={styles.actions}>
        <Button onClick={() => onAccept(markdown)}>{accept}</Button>
        <Button kind="quiet" onClick={onDrop}>
          {drop}
        </Button>
      </div>
    </section>
  );
}
