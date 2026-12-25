import { type FormEvent, useRef, useState } from "react";
import type { Provider } from "../../../lib/bindings";
import { call } from "../../../lib/ipc";
import { asProblem } from "../../../lib/problems";
import { Button, Row, TextField, toast, toastProblem } from "../../../ui";
import styles from "../settings.module.css";
import { Good } from "./Good";
import { OutsideLink } from "./outside";
import { Anchor } from "./Setting";

interface KeySettingProps {
  provider: Provider;
  onAccepted: () => void;
  onRemoved: () => void;
}

/** Your own key for an online service. It is checked before it is saved, and never shown again. */
export function KeySetting({ provider, onAccepted, onRemoved }: KeySettingProps) {
  const { id, name, hasKey } = provider;
  const row = useRef<HTMLDivElement>(null);
  const remove = () =>
    call("delete_key", { provider: id }).then(() => {
      toast(`The ${name} key was removed.`);
      onRemoved();
    }, toastProblem);
  const accepted = () => {
    toast(`${name} accepted your key.`);
    // The field is gone now; the focus stays in this row instead of falling back to the start.
    row.current?.focus();
    onAccepted();
  };
  return (
    <Anchor id="key">
      <div ref={row} tabIndex={-1} className={styles.anchor}>
        {hasKey ? (
          <Row title={`${name} key`} hint="Saved on this computer. Talx never shows it again.">
            <Good>Saved</Good>
            <Button aria-label={`Remove the ${name} key`} onClick={remove}>
              Remove
            </Button>
          </Row>
        ) : (
          <KeyForm key={id} provider={provider} onAccepted={accepted} />
        )}
      </div>
    </Anchor>
  );
}

function KeyForm({ provider, onAccepted }: Pick<KeySettingProps, "provider" | "onAccepted">) {
  const { id, name, keyUrl } = provider;
  const [key, setKey] = useState("");
  const [checking, setChecking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const check = async (typed: string) => {
    if (checking) return;
    if (!typed) return setError("Paste your key first.");
    setChecking(true);
    setError(null);
    try {
      const { ok, problem } = await call("save_key", { provider: id, key: typed });
      if (ok) return onAccepted();
      setError(problem?.message ?? `${name} did not accept this key.`);
    } catch (failure) {
      setError(asProblem(failure).message);
    }
    setChecking(false);
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    check(key.trim());
  };
  return (
    <Row
      title={`${name} key`}
      hint={keyUrl && <OutsideLink to={keyUrl}>Get a key from {name}</OutsideLink>}
      below={
        <form className={styles.keyForm} onSubmit={submit}>
          <TextField
            type="password"
            label={`${name} key`}
            hideLabel
            placeholder="Paste your key"
            spellCheck={false}
            value={key}
            error={error}
            onChange={setKey}
            onPaste={(event) => {
              const pasted = event.clipboardData.getData("text").trim();
              if (!pasted) return;
              event.preventDefault();
              setKey(pasted);
              check(pasted);
            }}
          />
          <Button type="submit" busy={checking}>
            {checking ? "Checking" : "Save key"}
          </Button>
        </form>
      }
    />
  );
}
