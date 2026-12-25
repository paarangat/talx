import { useState } from "react";
import type { LocalModel } from "../../../lib/bindings";
import { call } from "../../../lib/ipc";
import { useModels } from "../../../lib/queries";
import { Button, toastProblem } from "../../../ui";
import styles from "../settings.module.css";
import { CheckDialog, toggled } from "./CheckDialog";
import { knows, LANGUAGES, languageName, listed, missingFrom, modelFor } from "./languages";
import { Setting } from "./Setting";
import { useSave } from "./useSave";

export function LanguagesSetting() {
  const { settings, save } = useSave();
  const { data: models = [] } = useModels();
  const [open, setOpen] = useState(false);
  const { languages, place, localModel } = settings.speech;
  const model = place === "device" ? models.find(({ id }) => id === localModel) : undefined;
  const items = LANGUAGES.map((id) => {
    const unknown = model !== undefined && !knows(model, id);
    return {
      id,
      label: languageName(id),
      tucked: unknown,
      hint: unknown ? `${model.name} does not know it` : undefined,
    };
  });
  const missing = model ? missingFrom(model, languages) : [];
  return (
    <Setting
      id="languages"
      title="Languages I speak"
      hint={
        languages.length
          ? listed(languages.map(languageName))
          : "Talx works it out as you speak. Choosing helps if it guesses wrong."
      }
      below={model && missing.length > 0 && <Offer {...{ models, model, missing, languages }} />}
    >
      <Button aria-label="Choose languages" onClick={() => setOpen(true)}>
        Choose
      </Button>
      <CheckDialog
        open={open}
        onClose={() => setOpen(false)}
        title="Languages I speak"
        lead={
          model
            ? `These are the ones ${model.name} knows. Search to see others. With none ticked, Talx works it out.`
            : "With none ticked, Talx works it out as you speak."
        }
        searchLabel="Find a language"
        nothing="No voice model here knows a language with this name."
        items={items}
        chosen={languages}
        onToggle={(id) => save({ speech: { languages: toggled(languages, id) } })}
      />
    </Setting>
  );
}

interface OfferProps {
  models: LocalModel[];
  model: LocalModel;
  missing: string[];
  languages: string[];
}

/** The model in use does not know a chosen language: says so and offers one that does. */
function Offer({ models, model, missing, languages }: OfferProps) {
  const { save } = useSave();
  const better = modelFor(models, languages);
  const lacks = `${model.name} does not know ${listed(missing.map(languageName))}.`;
  if (!better)
    return (
      <p role="status" className={styles.note}>
        {lacks} No other model knows all the languages you chose.
      </p>
    );
  const ready = better.state === "ready";
  const waiting = better.state === "downloading" || better.state === "checking";
  const run = () =>
    ready
      ? save({ speech: { localModel: better.id } })
      : call("download_model", { id: better.id }).catch(toastProblem);
  return (
    <div role="status" className={styles.note}>
      <span>
        {lacks} {better.name} does.
      </span>
      <Button busy={waiting} onClick={run}>
        {ready ? `Use ${better.name}` : waiting ? "Downloading" : `Download ${better.name}`}
      </Button>
    </div>
  );
}
