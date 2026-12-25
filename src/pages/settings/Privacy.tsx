import type { AudioRetention, HistoryRetention } from "../../lib/bindings";
import { plural } from "../../lib/format";
import { call } from "../../lib/ipc";
import { useProviders } from "../../lib/queries";
import { link } from "../../lib/router";
import { Button, type Option, Section, toast, toastProblem } from "../../ui";
import { EraseSetting } from "./parts/EraseSetting";
import { whatLeaves, wordsLeave } from "./parts/leaves";
import { askForFile, askForFolder, askWhereToSave } from "./parts/outside";
import { PrivateApps } from "./parts/PrivateApps";
import { Anchor, SelectSetting, Setting, SwitchSetting } from "./parts/Setting";
import { useSave } from "./parts/useSave";
import styles from "./settings.module.css";

// Longest first, so that "further down" means "deletes more".
const HISTORY: Option<HistoryRetention>[] = [
  { value: "forever", label: "Forever" },
  { value: "days90", label: "90 days" },
  { value: "days30", label: "30 days" },
  { value: "days7", label: "7 days" },
  { value: "day1", label: "1 day" },
  { value: "nothing", label: "Never" },
];
const AUDIO: Option<AudioRetention>[] = [
  { value: "forever", label: "Forever" },
  { value: "days30", label: "30 days" },
  { value: "days7", label: "7 days" },
  { value: "untilWritten", label: "Until it is written" },
];

const place = <T,>(options: Option<T>[], value: T) => options.findIndex((option) => option.value === value);

export function Privacy() {
  const { settings, save } = useSave();
  const { history, audio, privateMode } = settings.privacy;
  /** A shorter time deletes what is older, so there is a way back. */
  const warn = (what: string, undo: () => void) =>
    toast(`${what} older than this will be deleted.`, { action: { label: "Undo", run: undo } });
  const keepHistory = async (next: HistoryRetention) => {
    const saved = await save({ privacy: { history: next } });
    if (saved && place(HISTORY, next) > place(HISTORY, history))
      warn("Dictations", () => save({ privacy: { history } }));
  };
  const keepAudio = async (next: AudioRetention) => {
    const saved = await save({ privacy: { audio: next } });
    if (saved && place(AUDIO, next) > place(AUDIO, audio))
      warn("Recordings", () => save({ privacy: { audio } }));
  };
  return (
    <>
      <Section title="Privacy" hint="Talx has no account and sends no usage data.">
        <Leaves />
      </Section>
      <Section level={3} title="What Talx keeps">
        <SwitchSetting
          id="private-mode"
          title="Private mode"
          hint="While it is on, nothing you say is saved anywhere."
          checked={privateMode}
          onChange={(on) => save({ privacy: { privateMode: on } })}
        />
        <SelectSetting
          id="history"
          title="Keep my dictations"
          value={history}
          options={HISTORY}
          onChange={keepHistory}
        />
        <SelectSetting
          id="recordings"
          title="Keep the recordings"
          hint="So you can play them back or try another model."
          value={audio}
          options={AUDIO}
          onChange={keepAudio}
        />
        <PrivateApps />
      </Section>
      <YourData />
    </>
  );
}

function Leaves() {
  const { settings } = useSave();
  const { data: providers } = useProviders();
  if (!providers) return null;
  const leaving = whatLeaves(settings, providers);
  return (
    <Anchor id="leaves">
      <div className={styles.leaves}>
        <h3>What leaves this computer</h3>
        <ul>
          {!wordsLeave(leaving) && (
            <li>
              <strong>Nothing you say or write</strong>
              <span>It is all worked out here.</span>
            </li>
          )}
          {leaving.map(({ what, why, to }) => (
            <li key={what}>
              <strong>{what}</strong>
              <span>
                {why}{" "}
                <a className="link" {...link(to)}>
                  Change<span className="sr">: {what}</span>
                </a>
              </span>
            </li>
          ))}
        </ul>
        {settings.privacy.privateMode && wordsLeave(leaving) && (
          <p>Private mode does not change this. It only keeps Talx from saving.</p>
        )}
      </div>
    </Anchor>
  );
}

function YourData() {
  const { settings, save } = useSave();
  const { markdownFolder } = settings.notes;
  const saveCopy = async () => {
    const path = await askWhereToSave(`Talx ${new Date().toLocaleDateString("en-CA")}.json`);
    if (!path) return;
    await call("export_data", { path });
    toast("The copy is saved.");
  };
  const bringIn = async () => {
    const path = await askForFile();
    if (!path) return;
    const { added, skipped } = await call("import_data", { path });
    const known = skipped ? ` ${plural(skipped, "entry", "entries")} left out.` : "";
    toast(`${plural(added, "entry", "entries")} added.${known}`);
  };
  const chooseFolder = async () => {
    const folder = await askForFolder();
    if (folder) await save({ notes: { markdownFolder: folder } });
  };
  return (
    <Section level={3} title="Your data">
      <Setting
        id="export"
        title="Save a copy of everything"
        hint="Dictations, notes, dictionary, snippets and styles in one file. No recordings and no keys."
      >
        <Button onClick={() => saveCopy().catch(toastProblem)}>Save a copy</Button>
      </Setting>
      <Setting id="import" title="Bring in a copy" hint="From another computer. What is here already stays.">
        <Button onClick={() => bringIn().catch(toastProblem)}>Choose a file</Button>
      </Setting>
      <Setting
        id="notes-folder"
        title="Keep my notes as files too"
        hint={<span dir="auto">{markdownFolder ?? "Plain Markdown files, in a folder you choose."}</span>}
      >
        {markdownFolder && (
          <Button kind="quiet" onClick={() => save({ notes: { markdownFolder: null } })}>
            Stop
          </Button>
        )}
        <Button onClick={() => chooseFolder().catch(toastProblem)}>
          {markdownFolder ? "Change" : "Choose a folder"}
        </Button>
      </Setting>
      <EraseSetting />
    </Section>
  );
}
