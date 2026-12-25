import { useState } from "react";
import type { Provider, ProviderId } from "../../lib/bindings";
import { useModels, useProviders } from "../../lib/queries";
import { link } from "../../lib/router";
import { Section, TextField } from "../../ui";
import { Choices } from "./parts/Choices";
import { LanguagesSetting } from "./parts/LanguagesSetting";
import { ModelSetting } from "./parts/ModelSetting";
import { OnlineService } from "./parts/OnlineService";
import { Anchor, including, SelectSetting, Setting, SwitchSetting } from "./parts/Setting";
import { useDraft } from "./parts/useDraft";
import { useSave } from "./parts/useSave";
import styles from "./settings.module.css";

const READY = [
  { value: 0, label: "Not at all" },
  { value: 5, label: "5 minutes" },
  { value: 30, label: "30 minutes" },
  { value: 120, label: "2 hours" },
];

export function Voice() {
  const { settings, save } = useSave();
  const { data: providers } = useProviders();
  /** A service that was picked but has no key yet, so it is not in use. */
  const [asked, setAsked] = useState<ProviderId | null>(null);
  if (!providers) return null;
  const { speech } = settings;
  const online = providers.filter((one) => one.speech && !one.local);
  const place = asked ? "cloud" : speech.place;
  const service = online.find(({ id }) => id === (asked ?? speech.cloudProvider)) ?? online[0];

  const change = async (id: ProviderId) => {
    await save({ speech: { place: "cloud", cloudProvider: id, cloudModel: "" } });
    setAsked(null);
  };
  /** Without a key nothing could be heard, so the switch happens when there is one. */
  const pick = (wanted: Provider | undefined) => {
    if (wanted?.hasKey) change(wanted.id);
    else if (wanted) setAsked(wanted.id);
  };
  const stayHere = () => {
    setAsked(null);
    if (speech.place !== "device") save({ speech: { place: "device" } });
  };
  return (
    <>
      <Section title="Voice model" hint="Turns what you say into words.">
        <Anchor id="place">
          <Choices
            label="Where your speech becomes words"
            value={place}
            onChange={(next) => (next === "device" ? stayHere() : pick(service))}
            choices={[
              {
                value: "device",
                title: "On this computer",
                hint: "Your recordings never leave it. Works without internet.",
              },
              {
                value: "cloud",
                title: "With an online service",
                hint: "With your own key. Your recordings are sent to that service.",
              },
            ]}
          />
        </Anchor>
      </Section>
      {place === "device" ? (
        <Models />
      ) : (
        service && (
          <OnlineService
            providers={online}
            provider={service}
            note={
              asked
                ? `Not in use yet. Talx switches over as soon as ${service.name} accepts your key.`
                : service.hasKey
                  ? undefined
                  : `Talx cannot hear you until there is a key for ${service.name}.`
            }
            onPick={(id) => pick(online.find((one) => one.id === id))}
            onAccepted={() => change(service.id)}
            onRemoved={stayHere}
          >
            <SpeechModel standard={service.defaultSpeechModel ?? ""} />
          </OnlineService>
        )
      )}
      <Section level={3} title="More">
        <LanguagesSetting />
        <SwitchSetting
          id="live-words"
          title="Show words while I talk"
          hint="A rough first version. The finished text replaces it."
          checked={speech.liveWords}
          onChange={(liveWords) => save({ speech: { liveWords } })}
        />
        {place === "device" && (
          <SelectSetting
            id="keep-ready"
            title="Keep the model ready"
            hint="After you talk. The next dictation starts faster, but the memory stays in use."
            value={speech.keepReadyMinutes}
            options={including(speech.keepReadyMinutes, READY, (minutes) => `${minutes} minutes`)}
            onChange={(keepReadyMinutes) => save({ speech: { keepReadyMinutes } })}
          />
        )}
      </Section>
    </>
  );
}

function Models() {
  const { settings, save } = useSave();
  const { data: models = [] } = useModels();
  const current = models.find(({ id }) => id === settings.speech.localModel);
  const change = (localModel: string) => save({ speech: { localModel } });
  return (
    <Section level={3} title="Models">
      <Anchor id="models">
        {models.map((model) => (
          <ModelSetting
            key={model.id}
            model={model}
            inUse={model === current}
            onUse={() => change(model.id)}
            // With nothing to fall back on, the one you fetch is the one you want.
            onDownload={() => current?.state !== "ready" && model !== current && change(model.id)}
          />
        ))}
      </Anchor>
      <p className="quiet small">
        <a className="link" {...link("settings/about#credits")}>
          Who made these models
        </a>
      </p>
    </Section>
  );
}

function SpeechModel({ standard }: { standard: string }) {
  const { settings, save } = useSave();
  const [name, setName, saveNow] = useDraft(settings.speech.cloudModel, (cloudModel) =>
    save({ speech: { cloudModel: cloudModel.trim() } }),
  );
  return (
    <Setting id="speech-model" title="Model" hint="Leave it empty for the usual one.">
      <div className={styles.shortField}>
        <TextField
          label="Model"
          hideLabel
          placeholder={standard}
          spellCheck={false}
          value={name}
          onChange={setName}
          onBlur={saveNow}
        />
      </div>
    </Setting>
  );
}
