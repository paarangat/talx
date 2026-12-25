import { ChevronDown } from "lucide-react";
import { type FocusEvent, useEffect, useId, useRef, useState } from "react";
import { platform } from "../../../lib/platform";
import { keycaps, spokenShortcut } from "../../../lib/shortcut";
import { Button, Keys, Menu, Row } from "../../../ui";
import styles from "../settings.module.css";
import { type ShortcutAction, SINGLE_KEYS, STANDARD } from "./keys";
import { Anchor } from "./Setting";
import { useRecorder } from "./useRecorder";
import { useSave } from "./useSave";

interface ShortcutSettingProps {
  id: string;
  action: ShortcutAction;
  title: string;
  hint: string;
}

/** "⌥ Space" and a button. The button turns the row into a place to press new keys. */
export function ShortcutSetting(props: ShortcutSettingProps) {
  const { id, action, title, hint } = props;
  const { settings, save } = useSave();
  const [recording, setRecording] = useState(false);
  const [said, setSaid] = useState("");
  const change = useRef<HTMLButtonElement>(null);
  const wasRecording = useRef(false);
  useEffect(() => {
    if (wasRecording.current && !recording) change.current?.focus();
    wasRecording.current = recording;
  }, [recording]);

  const keys = settings.shortcuts[action];
  const done = async (next: string | null) => {
    setRecording(false);
    if (next === null || next === keys) return;
    if (await save({ shortcuts: { [action]: next } }))
      setSaid(next ? `Saved: ${spokenShortcut(next, platform)}` : "Saved: no shortcut");
  };
  return (
    <Anchor id={id}>
      {recording ? (
        <Recorder {...props} keys={keys} done={done} />
      ) : (
        <Row title={title} hint={hint}>
          {keys ? <Keys keys={keys} /> : <span className="quiet">None</span>}
          <Button ref={change} aria-label={`Change: ${title}`} onClick={() => setRecording(true)}>
            Change
          </Button>
        </Row>
      )}
      <span role="status" className="sr">
        {said}
      </span>
    </Anchor>
  );
}

interface RecorderProps extends ShortcutSettingProps {
  keys: string;
  done: (keys: string | null) => void;
}

function Recorder({ action, title, hint, keys, done }: RecorderProps) {
  const { pressed, problem, choose, onKeyDown, onKeyUp } = useRecorder(action, done);
  const help = useId();
  const box = useRef<HTMLDivElement>(null);
  const standard = STANDARD[action];
  // Going anywhere else means "leave it". The menu of single keys counts as in here.
  const onBlur = ({ relatedTarget }: FocusEvent) => {
    if (!(relatedTarget instanceof Element)) return;
    if (!box.current?.contains(relatedTarget) && !relatedTarget.closest("[role=menu]")) done(null);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only notices that the focus went elsewhere
    <div ref={box} onBlur={onBlur}>
      <Row
        title={title}
        hint={hint}
        below={
          <div className={styles.recorder}>
            <p role="alert" className={styles.reason}>
              {problem}
            </p>
            <p id={help} className="quiet small">
              Escape leaves it as it is. Backspace takes it away.
            </p>
            <div className={styles.recorderMore}>
              <Menu
                label="Keys that work alone"
                trigger={
                  <Button kind="quiet" icon={ChevronDown}>
                    Use a single key
                  </Button>
                }
                items={SINGLE_KEYS.map((key) => ({
                  label: spokenShortcut(key, platform),
                  onSelect: () => choose(key),
                }))}
              />
              {keys !== standard && (
                <Button kind="quiet" onClick={() => choose(standard)}>
                  {standard ? `Back to ${keycaps(standard, platform).join(" ")}` : "Back to none"}
                </Button>
              )}
            </div>
          </div>
        }
      >
        <input
          // biome-ignore lint/a11y/noAutofocus: you pressed "Change", so the next key belongs here
          autoFocus
          readOnly
          className={styles.keyField}
          aria-label={`New shortcut: ${title}`}
          aria-describedby={help}
          aria-invalid={problem ? true : undefined}
          placeholder="Press the keys"
          value={keycaps(pressed, platform).join(" ").trim()}
          onKeyDown={onKeyDown}
          onKeyUp={onKeyUp}
        />
        <Button onClick={() => done(null)}>Cancel</Button>
      </Row>
    </div>
  );
}
