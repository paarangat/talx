import { call } from "../../lib/ipc";
import { platform } from "../../lib/platform";
import { useAppInfo } from "../../lib/queries";
import { Button, CopyButton, Section, toastProblem } from "../../ui";
import { isSingleKey } from "./parts/keys";
import { PermissionSetting } from "./parts/PermissionSetting";
import { Setting } from "./parts/Setting";
import { ShortcutSetting } from "./parts/ShortcutSetting";
import { useSave } from "./parts/useSave";
import styles from "./settings.module.css";

export function Shortcuts() {
  const { settings } = useSave();
  const { data: info } = useAppInfo();
  if (!info) return null;
  if (!info.globalShortcuts) return <ThroughTheDesktop system={info.system} />;
  const single = Object.values(settings.shortcuts).some(isSingleKey);
  return (
    <Section title="Shortcuts" hint="They work in every app.">
      <ShortcutSetting
        id="talk"
        action="dictate"
        title="Talk"
        hint="Hold it, speak, let go. Or tap it, talk hands-free, and tap again."
      />
      {platform === "macos" && single && <PermissionSetting id="key-listening" pane="keyListening" />}
      <ShortcutSetting
        id="change-text"
        action="editSelection"
        title="Change the selected text"
        hint="Hold it and say what to do: “make this friendlier”."
      />
      <ShortcutSetting
        id="paste-again"
        action="pasteLast"
        title="Paste the last dictation again"
        hint="When it went to the wrong place."
      />
      <ShortcutSetting
        id="new-note"
        action="quickNote"
        title="Talk into a new note"
        hint="Press it once to begin and once to finish."
      />
      <ShortcutSetting
        id="cancel"
        action="cancel"
        title="Cancel"
        hint="Only while you talk. Nothing is written, and you can still undo."
      />
    </Section>
  );
}

const COMMANDS = [
  { id: "talk", title: "Talk", hint: "Starts, and stops the next time.", command: "talx toggle" },
  { id: "new-note", title: "Talk into a new note", hint: "Works the same way.", command: "talx note" },
  { id: "cancel", title: "Cancel", hint: "Nothing is written.", command: "talx cancel" },
];

/** Some Linux desktops do not let apps listen for keys, but can run a command for one. */
function ThroughTheDesktop({ system }: { system: string }) {
  return (
    <Section
      title="Shortcuts"
      hint={
        <>
          <p>
            {system} keeps shortcuts to itself, so you set them there: open the keyboard settings, add a
            shortcut of your own, and give it one of these commands.
          </p>
          <p className={styles.introAction}>
            <Button onClick={() => call("open_system_pane", { pane: "keyboard" }).catch(toastProblem)}>
              Open keyboard settings
            </Button>
          </p>
        </>
      }
    >
      {COMMANDS.map(({ command, ...row }) => (
        <Setting key={row.id} {...row}>
          <code className={`${styles.command} selectable`}>{command}</code>
          <CopyButton text={command} aria-label={`Copy: ${command}`} />
        </Setting>
      ))}
    </Section>
  );
}
