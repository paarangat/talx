import { AudioLines, ClipboardPaste, Copy, Trash2 } from "lucide-react";
import { useId, useRef, useState } from "react";
import type { Change, DictationDetail, Dictation as Said, Strength } from "../../lib/bindings";
import { day, duration, time } from "../../lib/format";
import { call } from "../../lib/ipc";
import { problemAction } from "../../lib/problems";
import { useDictation, useDictationChange, useSettings } from "../../lib/queries";
import { go } from "../../lib/router";
import {
  Button,
  CopyButton,
  Empty,
  MarkedText,
  Menu,
  type MenuItem,
  Page,
  Player,
  Switch,
  toast,
  toastProblem,
} from "../../ui";
import { Changes } from "./Changes";
import styles from "./Dictation.module.css";
import { EditableText } from "./EditableText";
import { oneWord, replaceWord } from "./oneWord";
import { unwritten } from "./SaidRow";
import { Teach } from "./Teach";
import { useReadAloud } from "./useReadAloud";

const BACK = { label: "Today", to: "home" };

function where({ app, delivery, status, durationMs }: Said): string {
  const long = duration(durationMs);
  const from = app ? `Said in ${app.name}, ${long}.` : `${long}.`;
  if (status !== "done") return from;
  if (delivery === "note") return `Written in a note, ${long}.`;
  if (delivery === "copied") return `Copied to your clipboard, ${long}.`;
  return app && delivery !== "nowhere" ? `Written in ${app.name}, ${long}.` : from;
}

const TIDY: Record<Strength, string> = {
  off: "No tidying",
  light: "Light tidying",
  medium: "Medium tidying",
  strong: "Strong tidying",
};

function remove(id: string) {
  call("delete_dictations", { ids: [id] })
    .then(() => {
      go("home");
      const run = () => void call("restore_dictations", { ids: [id] }).catch(toastProblem);
      toast("Deleted", { action: { label: "Undo", run } });
    })
    .catch(toastProblem);
}

/** Saved by hand. A corrected name can go straight into the dictionary. */
function offerToTeach(before: string, after: string) {
  const fixed = oneWord(before, after);
  if (!fixed) return toast("Saved");
  const run = () =>
    void call("teach_word", fixed)
      .then(() => toast(`From now on Talx writes ${fixed.word}.`))
      .catch(toastProblem);
  toast(`Saved. Always write ${fixed.word} for ${fixed.heard}?`, { action: { label: "Always", run } });
}

function Written({ detail }: { detail: DictationDetail }) {
  const { dictation, marks, changes, guard } = detail;
  const { id, text, raw, strength, language, hasAudio } = dictation;
  const { writing } = useSettings().settings;
  const [show, setShow] = useState(false);
  const [teaching, setTeaching] = useState<string | null>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const toggle = useId();
  const aloud = useReadAloud();

  const edit = useDictationChange((next: string) => call("set_dictation_text", { id, text: next }));
  const putBack = useDictationChange((change: Change) => call("put_back", { id, changeId: change.id }));
  const again = useDictationChange((how: Strength | "hear") =>
    how === "hear" ? call("retry_dictation", { id }) : call("restyle_dictation", { id, strength: how }),
  );
  /** Every change here can be taken back to the text as it is now. */
  const undoable = (message: string) => ({
    onSuccess: () =>
      toast(message, { action: { label: "Undo", run: () => edit.mutate(text, { onError: toastProblem }) } }),
    onError: toastProblem,
  });

  const selection = () => {
    const field = area.current;
    return (
      field ? field.value.slice(field.selectionStart, field.selectionEnd) : String(getSelection() ?? "")
    ).trim();
  };
  const tidy = (how: Strength): MenuItem => ({
    label: TIDY[how],
    onSelect: () => again.mutate(how, undoable("Written again")),
  });
  const strengths: Strength[] = writing.provider ? ["off", "light", "medium", "strong"] : ["off", "light"];
  const retries = strengths.filter((how) => how !== strength).map(tidy);
  if (hasAudio)
    retries.push({
      label: "Listen to the recording again",
      icon: AudioLines,
      onSelect: () => again.mutate("hear", undoable("Written again")),
    });
  if (!writing.provider)
    retries.push({ label: "Set up a writing model", onSelect: () => go("settings/writing") });

  return (
    <>
      {show ? (
        <p className={`${styles.text} selectable`} dir="auto">
          <MarkedText marks={marks} show />
        </p>
      ) : (
        <EditableText
          key={text}
          text={text}
          area={area}
          onSave={(next) =>
            edit.mutate(next, { onSuccess: () => offerToTeach(text, next), onError: toastProblem })
          }
        />
      )}
      {guard && <p className={styles.guard}>{guard}</p>}
      <div className={styles.tools}>
        {(changes.length > 0 || show) && (
          <div className={styles.switch}>
            <Switch id={toggle} checked={show} onChange={setShow} label="Show what changed" />
            <label htmlFor={toggle}>Show what changed</label>
          </div>
        )}
        <div className={styles.acts}>
          <Menu
            label="Try again with"
            trigger={<Button busy={again.isPending}>Try again with…</Button>}
            items={retries}
          />
          <Button onClick={() => setTeaching(selection())}>Teach a word</Button>
          {aloud.available && (
            <Button onClick={() => aloud.toggle(text, language)}>
              {aloud.reading ? "Stop reading" : "Read aloud"}
            </Button>
          )}
          <Menu
            label="More"
            trigger={<Button>More</Button>}
            items={[
              {
                label: "Copy what I said",
                icon: Copy,
                onSelect: () =>
                  call("copy_text", { text: raw })
                    .then(() => toast("Copied, word for word"))
                    .catch(toastProblem),
              },
              {
                label: "Paste it again",
                icon: ClipboardPaste,
                onSelect: () => void call("paste_dictation", { id }).catch(toastProblem),
              },
              { label: "Delete", icon: Trash2, danger: true, onSelect: () => remove(id) },
            ]}
          />
        </div>
      </div>
      {show && (
        <Changes
          changes={changes}
          fallback={toggle}
          onPutBack={(change) => putBack.mutate(change, undoable("Put back"))}
        />
      )}
      {teaching !== null && (
        <Teach
          heard={teaching}
          onClose={() => setTeaching(null)}
          onTaught={(heard, word) => {
            const fixed = replaceWord(text, heard, word);
            if (fixed === text) return toast(`From now on Talx writes ${word}.`);
            edit.mutate(fixed, undoable(`From now on Talx writes ${word}. Corrected here too.`));
          }}
        />
      )}
    </>
  );
}

/** There is a recording but no text yet. */
function Unwritten({ said }: { said: Said }) {
  const again = useDictationChange((id: string) => call("retry_dictation", { id }));
  const fix = said.problem && problemAction(said.problem);
  return (
    <>
      <p className={styles.text}>{unwritten(said)}</p>
      <div className={styles.tools}>
        <div className={styles.acts}>
          <Button
            kind="primary"
            busy={again.isPending}
            onClick={() => again.mutate(said.id, { onError: toastProblem })}
          >
            Try again
          </Button>
          {fix && <Button onClick={fix.run}>{fix.label}</Button>}
          <Button onClick={() => remove(said.id)}>Delete</Button>
        </div>
      </div>
    </>
  );
}

/** One dictation: hear it, read it, correct it, see and undo what Talx changed. */
export function Dictation({ id }: { id: string }) {
  const { data: detail, isError } = useDictation(id);
  if (isError)
    return (
      <Page title="Not here any more" back={BACK}>
        <Empty title="This dictation was deleted.">
          <p>Everything else you said is still in Today.</p>
        </Empty>
      </Page>
    );
  if (!detail) return null;
  const { dictation: said } = detail;
  const written = said.status === "done";
  return (
    <Page
      title={`${day(said.createdAt)} at ${time(said.createdAt)}`}
      back={BACK}
      lead={where(said)}
      action={written && <CopyButton kind="primary" text={said.text} />}
    >
      {said.levels.length > 0 && (
        <div className={styles.player}>
          <Player id={id} levels={said.levels} durationMs={said.durationMs} hasAudio={said.hasAudio} />
        </div>
      )}
      {written ? <Written detail={detail} /> : <Unwritten said={said} />}
    </Page>
  );
}
