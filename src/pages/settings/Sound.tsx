import { platform } from "../../lib/platform";
import { useMicrophones, usePermissions } from "../../lib/queries";
import { Section, Slider } from "../../ui";
import { MicrophoneTest } from "./parts/MicrophoneTest";
import { PermissionSetting } from "./parts/PermissionSetting";
import { including, SelectSetting, Setting, SwitchSetting } from "./parts/Setting";
import { playSample } from "./parts/sample";
import { useDraft } from "./parts/useDraft";
import { useSave } from "./parts/useSave";
import styles from "./settings.module.css";

const SILENCE = [
  { value: 0, label: "Never" },
  { value: 5, label: "5 seconds" },
  { value: 15, label: "15 seconds" },
  { value: 30, label: "30 seconds" },
  { value: 60, label: "1 minute" },
];
const PAUSE = [
  { value: 800, label: "Short" },
  { value: 1200, label: "Normal" },
  { value: 2500, label: "Long" },
];

export function Sound() {
  const { settings, save } = useSave();
  const { data: permissions } = usePermissions();
  const { capture } = settings;
  const heard = permissions?.microphone === "granted";
  return (
    <>
      <Section title="Mic and sound">
        {(platform === "macos" || !heard) && <PermissionSetting id="microphone-access" pane="microphone" />}
        <MicrophonePicker />
        <MicrophoneTest microphone={capture.microphone} />
        <SwitchSetting
          id="bluetooth"
          title="Avoid Bluetooth microphones"
          hint="Headsets lose the first words and make music sound flat. Talx takes the built-in one instead."
          checked={capture.avoidBluetooth}
          onChange={(avoidBluetooth) => save({ capture: { avoidBluetooth } })}
        />
      </Section>
      <Section level={3} title="While you talk">
        <SwitchSetting
          id="mute-others"
          title="Turn other sound off"
          hint="Music and videos come back when you are done."
          checked={capture.muteOthers}
          onChange={(muteOthers) => save({ capture: { muteOthers } })}
        />
        <SelectSetting
          id="silence"
          title="Stop after silence"
          hint="Only when you talk hands-free."
          value={capture.stopAfterSilenceSecs}
          options={including(capture.stopAfterSilenceSecs, SILENCE, (seconds) => `${seconds} seconds`)}
          onChange={(stopAfterSilenceSecs) => save({ capture: { stopAfterSilenceSecs } })}
        />
        <SelectSetting
          id="pause"
          title="Pause before Talx writes"
          hint="When it keeps listening and writes as you go."
          value={capture.pauseWritesAfterMs}
          options={including(capture.pauseWritesAfterMs, PAUSE, (ms) => `${ms / 1000} seconds`)}
          onChange={(pauseWritesAfterMs) => save({ capture: { pauseWritesAfterMs } })}
        />
      </Section>
      <Section level={3} title="Sounds">
        <SwitchSetting
          id="sounds"
          title="Sound when I start and stop"
          checked={capture.sounds}
          onChange={(sounds) => save({ capture: { sounds } })}
        />
        {capture.sounds && <Volume />}
      </Section>
    </>
  );
}

function MicrophonePicker() {
  const { settings, save } = useSave();
  const { data: microphones = [] } = useMicrophones();
  const { microphone, avoidBluetooth } = settings.capture;
  const standard = microphones.find(({ isDefault }) => isDefault);
  const chosen = microphones.find(({ id }) => id === microphone);
  const used = chosen ?? standard;
  const swapped = !chosen && standard?.bluetooth && avoidBluetooth;
  return (
    <SelectSetting
      id="microphone"
      title="Microphone"
      hint={
        microphone && !chosen
          ? "The one you chose is not connected. Until it is back, Talx follows the system."
          : used?.bluetooth && !swapped
            ? "Over Bluetooth your words are harder to make out. A built-in or cable microphone is better."
            : microphone
              ? undefined
              : used && `Now that is ${swapped ? "the built-in one" : used.name}.`
      }
      value={chosen ? microphone : null}
      options={[
        { value: null, label: "Same as the system" },
        ...microphones.map(({ id, name, bluetooth }) => ({
          value: id,
          label: name,
          hint: bluetooth ? "Bluetooth" : undefined,
        })),
      ]}
      onChange={(next) => save({ capture: { microphone: next } })}
    />
  );
}

const percent = (value: number) => `${Math.round(value * 100)} percent`;

function Volume() {
  const { settings, save } = useSave();
  const [volume, setVolume] = useDraft(
    settings.capture.soundVolume,
    (soundVolume) => {
      playSample(soundVolume);
      return save({ capture: { soundVolume } });
    },
    250,
  );
  return (
    <Setting id="volume" title="Volume" hint="You hear it when you let go.">
      <div className={styles.slider}>
        <Slider
          label="Volume"
          min={0.05}
          max={1}
          step={0.05}
          say={percent}
          value={volume}
          onChange={setVolume}
        />
      </div>
    </Setting>
  );
}
