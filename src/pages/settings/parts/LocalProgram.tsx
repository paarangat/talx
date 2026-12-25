import { type FormEvent, type ReactNode, useState } from "react";
import type { Provider, ProviderId } from "../../../lib/bindings";
import { Button, Section, TextField } from "../../../ui";
import styles from "../settings.module.css";
import { Good } from "./Good";
import { SelectSetting, Setting } from "./Setting";

interface LocalProgramProps {
  programs: Provider[];
  program: Provider;
  inUse: boolean;
  looking: boolean;
  /** Why it is not in use, after looking. */
  trouble?: string;
  address: string;
  /** The other computer the address leads to. */
  away: string | null;
  onPick: (id: ProviderId) => void;
  onLook: (address: string) => void;
  children?: ReactNode;
}

/** Ollama and its like: which one, whether it answers, and its address when it has its own. */
export function LocalProgram(props: LocalProgramProps) {
  const { programs, program, inUse, looking, trouble, address, away, onPick, onLook, children } = props;
  const [typed, setTyped] = useState(inUse ? address : "");
  const own = program.id === "custom" || (inUse && address !== "");
  const look = (event: FormEvent) => {
    event.preventDefault();
    onLook(typed.trim());
  };
  return (
    <Section level={3} title="Program">
      {away && <p className={styles.note}>This address is another computer: your text is sent to {away}.</p>}
      <SelectSetting
        id="program"
        title="Program"
        hint={program.blurb}
        value={program.id}
        options={programs.map(({ id, name, reachable }) => ({
          value: id,
          label: name,
          hint: reachable ? "Running" : undefined,
        }))}
        onChange={onPick}
      />
      {own ? (
        <Setting
          id="address"
          title="Address"
          hint="Of any server that speaks the way OpenAI does."
          below={
            <form className={styles.keyForm} onSubmit={look}>
              <TextField
                type="url"
                label="Address"
                hideLabel
                placeholder="http://localhost:8080/v1"
                spellCheck={false}
                value={typed}
                error={trouble}
                onChange={setTyped}
              />
              <Button type="submit" busy={looking} disabled={!typed.trim()}>
                {inUse ? "Check again" : "Use it"}
              </Button>
            </form>
          }
        />
      ) : (
        <Setting
          id="running"
          title={inUse ? "Ready" : "Not in use yet"}
          hint={
            <span role="status">
              {looking
                ? `Looking for ${program.name}`
                : (trouble ?? `Talx uses ${program.name} after each dictation.`)}
            </span>
          }
        >
          {inUse ? (
            <Good>In use</Good>
          ) : (
            <Button busy={looking} onClick={() => onLook("")}>
              Look again
            </Button>
          )}
        </Setting>
      )}
      {children}
    </Section>
  );
}
