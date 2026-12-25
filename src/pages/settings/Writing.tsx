import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { KeyCheck, Provider, ProviderId } from "../../lib/bindings";
import { call } from "../../lib/ipc";
import { asProblem } from "../../lib/problems";
import { keys, useProviders } from "../../lib/queries";
import { Section, TextArea } from "../../ui";
import { Choices } from "./parts/Choices";
import { LocalProgram } from "./parts/LocalProgram";
import { otherComputer } from "./parts/leaves";
import { OnlineService } from "./parts/OnlineService";
import { Anchor, SelectSetting, Setting } from "./parts/Setting";
import { TryWriting } from "./parts/TryWriting";
import { useDraft } from "./parts/useDraft";
import { useSave } from "./parts/useSave";

type Way = "rules" | "local" | "online";

/** Asks a service or program whether it answers, and which models it has. */
const answer = (provider: ProviderId, baseUrl: string) => ({
  queryKey: [...keys.providers, "answer", provider, baseUrl],
  queryFn: (): Promise<KeyCheck> =>
    call("check_provider", { provider, baseUrl }).catch((error) => ({
      ok: false,
      problem: asProblem(error),
      models: [],
    })),
});

export function Writing() {
  const { settings, save } = useSave();
  const { data: providers } = useProviders();
  const client = useQueryClient();
  /** Picked, but it cannot work yet: no key, or the program is not open. */
  const [asked, setAsked] = useState<{ id: ProviderId; trouble?: string } | null>(null);
  const [looking, setLooking] = useState(false);
  const { writing } = settings;
  const writers = providers?.filter((one) => one.writing || one.local) ?? [];
  const shown = writers.find(({ id }) => id === (asked ? asked.id : writing.provider));
  const inUse = shown !== undefined && !asked;
  const { data: models = [] } = useQuery({
    ...answer(shown?.id ?? "ollama", writing.baseUrl),
    enabled: inUse && (shown.local || shown.hasKey),
    select: (check) => check.models,
  });
  if (!providers) return null;
  const local = writers.filter((one) => one.local);
  const online = writers.filter((one) => !one.local);
  const way: Way = !shown ? "rules" : shown.local ? "local" : "online";

  const stopUsing = () => {
    setAsked(null);
    if (writing.provider) save({ writing: { provider: null, model: "", baseUrl: "" } });
  };
  const startWith = async (id: ProviderId) => {
    await save({ writing: { provider: id, model: "", baseUrl: "" } });
    setAsked(null);
  };
  const pickOnline = (wanted: Provider | undefined) => {
    if (wanted?.hasKey) startWith(wanted.id);
    else if (wanted) setAsked({ id: wanted.id });
  };
  /** Talx uses the program as soon as it answers and has a model. */
  const pickLocal = async (wanted: Provider | undefined, baseUrl = "") => {
    if (!wanted) return;
    const { id, name } = wanted;
    setAsked({ id });
    if (id === "custom" && !baseUrl) return;
    setLooking(true);
    const { ok, problem, models } = await client.fetchQuery({ ...answer(id, baseUrl), staleTime: 0 });
    setLooking(false);
    if (ok && models[0]) {
      await save({ writing: { provider: id, model: models[0], baseUrl } });
      setAsked(null);
    } else
      setAsked({
        id,
        trouble: ok
          ? `${name} is running but has no model yet. Add one there, then look again.`
          : (problem?.message ?? `${name} does not answer.`),
      });
  };
  const pickWay = (next: Way) => {
    if (next === "rules") stopUsing();
    else if (next === "local") pickLocal(local.find((one) => one.reachable) ?? local[0]);
    else pickOnline(online.find((one) => one.hasKey) ?? online[0]);
  };
  const away = otherComputer(writing.baseUrl);
  return (
    <>
      <Section
        title="Writing model"
        hint="Optional. It can follow you when you change your mind, fix grammar and rephrase."
      >
        <Anchor id="way">
          <Choices
            label="How your words are tidied"
            value={way}
            onChange={pickWay}
            choices={[
              {
                value: "rules",
                title: "No writing model",
                hint: "Talx still takes out filler words and adds punctuation. Your text stays here.",
              },
              {
                value: "local",
                title: "A model on this computer",
                hint: "Free, with Ollama, LM Studio or another program you run. Your text stays here.",
              },
              {
                value: "online",
                title: "An online service",
                hint: "With your own key. The text you dictate is sent to that service, not your voice.",
              },
            ]}
          />
        </Anchor>
      </Section>
      {shown && way === "local" && (
        <LocalProgram
          key={shown.id}
          programs={local}
          program={shown}
          inUse={inUse}
          looking={looking}
          trouble={asked?.trouble}
          address={writing.baseUrl}
          away={inUse ? away : null}
          onPick={(id) => pickLocal(local.find((one) => one.id === id))}
          onLook={(address) => pickLocal(shown, address)}
        >
          {inUse && <WritingModel models={models} standard={null} />}
        </LocalProgram>
      )}
      {shown && way === "online" && (
        <OnlineService
          providers={online}
          provider={shown}
          note={
            shown.hasKey
              ? undefined
              : asked
                ? `Not in use yet. Talx starts using ${shown.name} as soon as it accepts your key.`
                : `${shown.name} has no key yet, so Talx tidies without it.`
          }
          onPick={(id) => pickOnline(online.find((one) => one.id === id))}
          onAccepted={() => startWith(shown.id)}
          onRemoved={stopUsing}
        >
          <WritingModel models={models} standard={shown.defaultWritingModel} />
        </OnlineService>
      )}
      {inUse && <Instructions />}
      <TryWriting model={inUse} />
    </>
  );
}

/** `standard` is what a service uses when you do not choose. */
function WritingModel({ models, standard }: { models: string[]; standard: string | null }) {
  const { settings, save } = useSave();
  const { model } = settings.writing;
  const names = !model || models.includes(model) ? models : [model, ...models];
  const options = names.map((name) => ({ value: name, label: name }));
  if (standard !== null) options.unshift({ value: "", label: standard ? `Usual (${standard})` : "Usual" });
  return (
    <SelectSetting
      id="writing-model"
      title="Model"
      hint="Smaller ones answer faster. That is usually better here."
      value={model}
      options={options}
      onChange={(next) => save({ writing: { model: next } })}
    />
  );
}

function Instructions() {
  const { settings, save } = useSave();
  const [text, setText, saveNow] = useDraft(settings.writing.instructions, (instructions) =>
    save({ writing: { instructions } }),
  );
  return (
    <Section level={3} title="More">
      <Setting
        id="instructions"
        title="Your own instructions"
        hint="Added every time. For one app only, use Styles."
        below={
          <TextArea
            label="Your own instructions"
            hideLabel
            placeholder="Use British spelling."
            value={text}
            onChange={setText}
            onBlur={saveNow}
          />
        }
      />
    </Section>
  );
}
