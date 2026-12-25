import { type RefObject, useState } from "react";
import styles from "./Dictation.module.css";

interface EditableTextProps {
  text: string;
  onSave: (text: string) => void;
  area: RefObject<HTMLTextAreaElement | null>;
}

/** Looks like the text, is a text field. Saved when you leave it; Escape brings the old text back. */
export function EditableText({ text, onSave, area }: EditableTextProps) {
  const [draft, setDraft] = useState(text);
  const save = () => {
    const next = draft.trim();
    if (next && next !== text) onSave(next);
    else setDraft(text);
  };
  return (
    <div className={styles.edit} data-text={draft}>
      <textarea
        ref={area}
        rows={1}
        dir="auto"
        aria-label="Text, you can edit it"
        value={draft}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={save}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || draft === text) return;
          event.stopPropagation();
          setDraft(text);
        }}
      />
    </div>
  );
}
