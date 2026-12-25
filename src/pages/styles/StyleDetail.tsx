import { useId } from "react";
import type { Style } from "../../lib/ipc";
import { useSettings } from "../../lib/queries";
import { link } from "../../lib/router";
import { Button, Row, Section, Segmented, Switch, TextArea, TextField } from "../../ui";
import { StyleApps } from "./StyleApps";
import { StyleSample } from "./StyleSample";
import styles from "./Styles.module.css";
import { isRest, question, STRENGTHS, strengthOf, wantsModel } from "./strengths";
import { useDraft, type useStyleEdits } from "./useStyleEdits";

const HABITS = [
  {
    key: "dropFinalStop",
    title: "Leave out the last full stop",
    hint: "When it is one sentence, as people do in chat.",
  },
  { key: "lowerCase", title: "Start in lower case", hint: "No capital at the start of a sentence." },
  { key: "pressEnter", title: "Press Enter afterwards", hint: "Sends the message in most chat apps." },
] as const;

interface StyleDetailProps {
  style: Style;
  all: Style[];
  edits: ReturnType<typeof useStyleEdits>;
  onDelete: () => void;
}

/** One style, saved as you change it. */
export function StyleDetail({ style, all, edits, onDelete }: StyleDetailProps) {
  const id = useId();
  const { writing } = useSettings().settings;
  const change = (patch: Partial<Style>) => edits.change(style.id, patch);
  const name = useDraft(style.name, (text) => text.trim() && change({ name: text.trim() }));
  const instructions = useDraft(style.instructions, (text) => change({ instructions: text.trim() }));
  const setUp = (
    <a className="link" {...link("settings/writing")}>
      Set up a writing model
    </a>
  );
  return (
    <div className={styles.detail}>
      {!style.builtIn && (
        <div className={styles.name}>
          <TextField label="Name" error={name.value.trim() ? null : "Give it a name."} {...name} />
        </div>
      )}
      <h2>{question(style)}</h2>
      {isRest(style) ? (
        <p className="quiet">Used in every app that no other style covers.</p>
      ) : (
        <StyleApps
          style={style}
          all={all}
          onAdd={(app) => edits.giveApp(style, app)}
          onRemove={(app) => change({ apps: style.apps.filter((one) => one.id !== app.id) })}
        />
      )}
      <div className={styles.strength}>
        <Segmented
          big
          label={question(style)}
          value={style.strength}
          options={STRENGTHS}
          onChange={(strength) => change({ strength })}
        />
        <div className={styles.says} aria-live="polite">
          <p>{strengthOf(style)?.says}</p>
          {wantsModel(style) && !writing.provider && (
            <p className={styles.note}>
              This needs a writing model. Until there is one, Talx uses its own rules, as in Light. {setUp}
            </p>
          )}
        </div>
      </div>
      <StyleSample style={style} model={`${writing.provider} ${writing.model}`} />
      <Section title="Finishing touches" level={3}>
        {HABITS.map(({ key, title, hint }) => (
          <Row key={key} title={title} hint={hint} htmlFor={id + key}>
            <Switch
              id={id + key}
              label={title}
              checked={style[key]}
              onChange={(on) => change({ [key]: on })}
            />
          </Row>
        ))}
      </Section>
      <div className={styles.instructions}>
        <TextArea
          label="Extra instructions"
          hint={
            writing.provider ? (
              "In your own words, such as “Use British spelling.”"
            ) : (
              <>In your own words. Only a writing model can follow them. {setUp}</>
            )
          }
          {...instructions}
        />
      </div>
      {!style.builtIn && (
        <Button kind="danger" onClick={onDelete}>
          Delete style
        </Button>
      )}
    </div>
  );
}
