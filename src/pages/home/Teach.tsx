import { useId, useState } from "react";
import { call } from "../../lib/ipc";
import { Button, Dialog, TextField, toastProblem } from "../../ui";
import styles from "./Dictation.module.css";

interface TeachProps {
  /** What was selected in the text, if anything. */
  heard: string;
  onClose: () => void;
  onTaught: (heard: string, word: string) => void;
}

export function Teach({ heard: selected, onClose, onTaught }: TeachProps) {
  const [heard, setHeard] = useState(selected);
  const [word, setWord] = useState("");
  const form = useId();
  const ready = Boolean(heard.trim() && word.trim());
  const teach = async () => {
    if (!ready) return;
    try {
      await call("teach_word", { heard: heard.trim(), word: word.trim() });
      onTaught(heard.trim(), word.trim());
      onClose();
    } catch (error) {
      toastProblem(error);
    }
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title="Teach a word"
      actions={
        <>
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="primary" type="submit" form={form} disabled={!ready}>
            Teach
          </Button>
        </>
      }
    >
      <form
        id={form}
        className={styles.teach}
        onSubmit={(event) => {
          event.preventDefault();
          teach();
        }}
      >
        <p>Names and special words go into your dictionary, so that Talx gets them right from now on.</p>
        <TextField label="Talx heard" value={heard} onChange={setHeard} autoFocus={!selected} />
        <TextField label="Write it as" value={word} onChange={setWord} autoFocus={Boolean(selected)} />
      </form>
    </Dialog>
  );
}
