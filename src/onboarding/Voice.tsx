import { Plus, X } from "lucide-react";
import type { LocalModel, Place } from "../lib/bindings";
import { number, size } from "../lib/format";
import { call } from "../lib/ipc";
import { useModels, useSettings } from "../lib/queries";
import { LANGUAGES, languageName, listed, missingFrom } from "../pages/settings/parts/languages";
import { Button, Icon, Menu, Progress, Row, Segmented, Select, toastProblem } from "../ui";
import { Cloud } from "./Cloud";
import { suitable } from "./languages";
import styles from "./Onboarding.module.css";
import { Step } from "./Step";
import type { Way } from "./steps";

export const isComing = ({ state }: LocalModel) => state === "downloading" || state === "checking";

export const Download = ({ model }: { model: LocalModel }) => (
  <Progress
    label={`${model.name} is downloading`}
    value={model.downloadedBytes / model.sizeBytes}
    detail={
      model.state === "checking"
        ? "Checking"
        : `${number(Math.round(model.downloadedBytes / 1e6))} of ${size(model.sizeBytes)}`
    }
  />
);

function Languages({ value, onChange }: { value: string[]; onChange: (languages: string[]) => void }) {
  return (
    <Row
      title="You speak"
      hint={value.length ? "Add every language you mix in." : "Any language. Naming yours helps."}
    >
      <div className={styles.languages}>
        {value.map((code) => (
          <Button
            key={code}
            aria-label={`Remove ${languageName(code)}`}
            onClick={() => onChange(value.filter((other) => other !== code))}
          >
            <span className={styles.language}>
              {languageName(code)}
              <Icon of={X} />
            </span>
          </Button>
        ))}
        <Menu
          label="Languages"
          trigger={
            <Button kind="quiet" icon={Plus}>
              Add language
            </Button>
          }
          items={LANGUAGES.filter((code) => !value.includes(code)).map((code) => ({
            label: languageName(code),
            onSelect: () => onChange([...value, code]),
          }))}
        />
      </div>
    </Row>
  );
}

function describe(model: LocalModel, languages: string[]) {
  const missing = missingFrom(model, languages).map(languageName);
  if (missing.length) return `This one does not know ${listed(missing)}.`;
  if (model.state === "ready") return `${model.languageNote}. It is on this computer already.`;
  return `${model.blurb} ${model.languageNote}, ${size(model.sizeBytes)}.`;
}

/** Step 2: what turns speech into words, on this computer or at a service of your choice. */
export function Voice({ way }: { way: Way }) {
  const { settings, update } = useSettings();
  const { data: models } = useModels();
  const { languages, localModel, place } = settings.speech;
  const model = models?.find(({ id }) => id === localModel) ?? models?.find((one) => one.recommended);
  if (!models || !model) return null;

  const speak = (next: string[]) => use(suitable(models, next, model.id), next);
  function use(id: string, spoken = languages) {
    // Nobody wants to pay for two downloads.
    if (id !== model?.id && model?.state === "downloading")
      call("cancel_download", { id: model.id }).catch(toastProblem);
    update({ speech: { localModel: id, languages: spoken } }).catch(toastProblem);
  }
  const where = (
    <Segmented<Place>
      label="Where speech becomes words"
      value={place}
      onChange={(next) => update({ speech: { place: next } }).catch(toastProblem)}
      options={[
        { value: "device", label: "On this computer" },
        { value: "cloud", label: "With a cloud service" },
      ]}
    />
  );
  const speaking = <Languages value={languages} onChange={speak} />;
  if (place === "cloud")
    return (
      <Cloud way={way}>
        {where}
        {speaking}
      </Cloud>
    );

  const here = model.state === "ready" || isComing(model);
  const download = () => {
    call("download_model", { id: model.id }).catch(toastProblem);
    way.next();
  };
  return (
    <Step
      way={way}
      title="Get the voice model"
      lead="It turns speech into words on this computer, so nothing you say is sent anywhere. You can go on while it downloads."
      action={here ? { label: "Continue", run: way.next } : { label: "Download and continue", run: download }}
      skip={here ? undefined : "Talx cannot write without a voice model. You can get one later in Settings."}
    >
      {where}
      {speaking}
      <Row
        title="Voice model"
        hint={describe(model, languages)}
        below={isComing(model) && <Download model={model} />}
      >
        <Select
          label="Voice model"
          value={model.id}
          onChange={use}
          options={models.map(({ id, name, languageNote, sizeBytes }) => ({
            value: id,
            label: name,
            hint: `${languageNote}, ${size(sizeBytes)}`,
          }))}
        />
      </Row>
    </Step>
  );
}
