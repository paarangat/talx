import type { PasteMethod, PillAnchor, PillVisibility } from "../../lib/bindings";
import { call } from "../../lib/ipc";
import { platform } from "../../lib/platform";
import { Button, type Option, Section, Slider, toastProblem } from "../../ui";
import { PermissionSetting } from "./parts/PermissionSetting";
import { SelectSetting, Setting, SwitchSetting } from "./parts/Setting";
import { useDraft } from "./parts/useDraft";
import { useSave } from "./parts/useSave";
import styles from "./settings.module.css";

const SHOW: Option<PillVisibility>[] = [
  { value: "always", label: "Always" },
  { value: "whileTalking", label: "While I talk" },
  { value: "never", label: "Never" },
];
const WHERE: Option<PillAnchor>[] = [
  { value: "bottom", label: "Bottom" },
  { value: "bottomLeft", label: "Bottom left" },
  { value: "bottomRight", label: "Bottom right" },
  { value: "top", label: "Top" },
];
const HOW: Option<PasteMethod>[] = [
  { value: "paste", label: "Paste it" },
  { value: "type", label: "Type it" },
  { value: "copyOnly", label: "Only copy it" },
];
const MEANS: Record<PasteMethod, string> = {
  paste: "All at once. Works in nearly every app.",
  type: "Letter by letter, for the rare app that refuses a paste.",
  copyOnly: "Your words wait on the clipboard, and you paste them.",
};

export function General() {
  const { settings, save } = useSave();
  const { general, pill, output } = settings;
  return (
    <>
      <Section title="General">
        <SwitchSetting
          id="login"
          title="Open Talx when I log in"
          hint="So the shortcut always works."
          checked={general.launchAtLogin}
          onChange={(launchAtLogin) => save({ general: { launchAtLogin } })}
        />
        <SwitchSetting
          id="updates"
          title="Look for new versions"
          hint="Talx asks GitHub, and tells you when there is one."
          checked={general.checkForUpdates}
          onChange={(checkForUpdates) => save({ general: { checkForUpdates } })}
        />
        <Setting
          id="quit"
          title="Quit Talx"
          hint="Closing the window is not enough: Talx stays, so the shortcut keeps working."
        >
          <Button onClick={() => call("quit").catch(toastProblem)}>Quit</Button>
        </Setting>
      </Section>
      <Section level={3} title="The pill">
        <SelectSetting
          id="pill"
          title="Show the pill"
          hint="While you do not talk it is a thin line at the edge of the screen."
          value={pill.show}
          options={SHOW}
          onChange={(show) => save({ pill: { show } })}
        />
        {pill.show !== "never" && (
          <SelectSetting
            id="pill-place"
            title="Where it sits"
            value={pill.anchor}
            options={WHERE}
            onChange={(anchor) => save({ pill: { anchor } })}
          />
        )}
      </Section>
      <Section level={3} title="Your words in other apps">
        {platform === "macos" && output.method !== "copyOnly" && (
          <PermissionSetting id="typing-access" pane="typing" />
        )}
        <SelectSetting
          id="method"
          title="How Talx writes them"
          hint={MEANS[output.method]}
          value={output.method}
          options={HOW}
          onChange={(method) => save({ output: { method } })}
        />
        {output.method === "paste" && (
          <SwitchSetting
            id="clipboard"
            title="Put my clipboard back"
            hint="What you copied before stays there."
            checked={output.restoreClipboard}
            onChange={(restoreClipboard) => save({ output: { restoreClipboard } })}
          />
        )}
        <SwitchSetting
          id="space"
          title="End with a space"
          hint="So the next dictation does not run into this one."
          checked={output.trailingSpace}
          onChange={(trailingSpace) => save({ output: { trailingSpace } })}
        />
        <SwitchSetting
          id="spoken"
          title="Follow spoken commands"
          hint="“New line”, “scratch that”, “press enter” and the rest."
          checked={output.spokenCommands}
          onChange={(spokenCommands) => save({ output: { spokenCommands } })}
        />
      </Section>
      <Section level={3} title="Your numbers">
        <SwitchSetting
          id="stats"
          title="Show them on Home"
          hint="Words, time saved and days in a row."
          checked={general.showStats}
          onChange={(showStats) => save({ general: { showStats } })}
        />
        {general.showStats && <TypingSpeed />}
      </Section>
    </>
  );
}

const speed = (words: number) => `${words} words a minute`;

function TypingSpeed() {
  const { settings, save } = useSave();
  const [words, setWords] = useDraft(settings.general.typingWpm, (typingWpm) =>
    save({ general: { typingWpm } }),
  );
  return (
    <Setting
      id="typing-speed"
      title="How fast I type"
      hint={`${speed(words)}. Time saved is counted against it.`}
    >
      <div className={styles.slider}>
        <Slider
          label="How fast I type"
          min={10}
          max={120}
          step={5}
          say={speed}
          value={words}
          onChange={setWords}
        />
      </div>
    </Setting>
  );
}
