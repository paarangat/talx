import { type FormEvent, useId, useState } from "react";
import { call } from "../../../lib/ipc";
import { asProblem } from "../../../lib/problems";
import { Button, Dialog, TextField, toast } from "../../../ui";
import { Setting } from "./Setting";

const WORD = "erase";

/** The only thing in Talx that asks you to type a word first, because nothing brings it back. */
export function EraseSetting() {
  const [open, setOpen] = useState(false);
  return (
    <Setting id="erase" title="Erase everything" hint="All dictations, recordings, notes and keys.">
      <Button onClick={() => setOpen(true)}>Erase…</Button>
      {open && <Confirm onClose={() => setOpen(false)} />}
    </Setting>
  );
}

function Confirm({ onClose }: { onClose: () => void }) {
  const [typed, setTyped] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const form = useId();
  const sure = typed.trim().toLowerCase() === WORD;
  const erase = async (event: FormEvent) => {
    event.preventDefault();
    if (!sure || busy) return;
    setBusy(true);
    try {
      await call("erase_everything");
      toast("Everything was erased.");
      onClose();
    } catch (failure) {
      setError(asProblem(failure).message);
      setBusy(false);
    }
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title="Erase everything?"
      actions={
        <>
          <Button onClick={onClose}>Keep it</Button>
          <Button kind="danger" type="submit" form={form} busy={busy} disabled={!sure}>
            Erase everything
          </Button>
        </>
      }
    >
      <form id={form} onSubmit={erase}>
        <p>
          Dictations, recordings, notes, dictionary, snippets, your styles and saved keys. Nothing brings them
          back. Voice models stay.
        </p>
        <br />
        <TextField
          label={`Type “${WORD}” to go on`}
          value={typed}
          error={error}
          onChange={setTyped}
          spellCheck={false}
        />
      </form>
    </Dialog>
  );
}
