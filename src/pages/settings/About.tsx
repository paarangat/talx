import { useState } from "react";
import type { UpdateInfo } from "../../lib/bindings";
import { call } from "../../lib/ipc";
import { asProblem } from "../../lib/problems";
import { useAppInfo, useModels } from "../../lib/queries";
import { Button, Section, toastProblem } from "../../ui";
import { OutsideLink, openLink, REPOSITORY } from "./parts/outside";
import { Anchor, Setting } from "./parts/Setting";
import { useSave } from "./parts/useSave";
import styles from "./settings.module.css";

export function About() {
  const { save } = useSave();
  const { data: info } = useAppInfo();
  if (!info) return null;
  return (
    <>
      <Section title={`Talx ${info.version}`} hint="Free and open source, under the MIT licence.">
        <Updates />
        <Setting id="source" title="Source code" hint="Read it, change it, build it yourself.">
          <Button onClick={() => openLink(REPOSITORY)}>Open on GitHub</Button>
        </Setting>
        <Setting
          id="report"
          title="Report a problem"
          hint={`Opens GitHub in your browser. It helps to mention Talx ${info.version} and ${info.system}.`}
        >
          <Button onClick={() => openLink(`${REPOSITORY}/issues/new`)}>Report</Button>
        </Setting>
        <Setting id="data-folder" title="Data folder" hint="Where Talx keeps everything on this computer.">
          <Button onClick={() => call("open_data_folder").catch(toastProblem)}>Open folder</Button>
        </Setting>
        <Setting id="welcome" title="See the welcome steps again">
          <Button onClick={() => save({ onboardingDone: false })}>Start</Button>
        </Setting>
      </Section>
      <Credits />
    </>
  );
}

type Update =
  { state: "unknown" | "checking" | "newest" | "installing" } | { state: "found"; found: UpdateInfo };

function Updates() {
  const [update, setUpdate] = useState<Update>({ state: "unknown" });
  const [problem, setProblem] = useState<string | null>(null);
  const failed = (error: unknown) => {
    setProblem(asProblem(error).message);
    setUpdate({ state: "unknown" });
  };
  const look = () => {
    setProblem(null);
    setUpdate({ state: "checking" });
    call("check_for_update").then(
      (found) => setUpdate(found ? { state: "found", found } : { state: "newest" }),
      failed,
    );
  };
  const install = () => {
    setUpdate({ state: "installing" });
    call("install_update").catch(failed);
  };
  const found = update.state === "found" ? update.found : null;
  const says = {
    unknown: "Talx downloads one only when you say so.",
    checking: "Looking for a new version.",
    newest: "You have the newest version.",
    installing: "Downloading. Talx restarts by itself.",
    found: found && `Version ${found.version} is ready to install.`,
  }[update.state];
  return (
    <Setting
      id="update"
      title="New version"
      hint={<span role="status">{problem ?? says}</span>}
      below={found?.notes && <p className={`${styles.news} selectable`}>{found.notes}</p>}
    >
      {found ? (
        <Button onClick={install}>Install and restart</Button>
      ) : (
        <Button busy={update.state === "checking" || update.state === "installing"} onClick={look}>
          Check for updates
        </Button>
      )}
    </Setting>
  );
}

const LICENCES: Record<string, string> = {
  "CC BY 4.0": "https://creativecommons.org/licenses/by/4.0/",
  "OpenMDW 1.1": "https://openmdw.ai/license/1-1/",
  "Apache 2.0": "https://www.apache.org/licenses/LICENSE-2.0",
  MIT: "https://opensource.org/license/mit",
};

function Credits() {
  const { data: models = [] } = useModels();
  return (
    <Section level={3} title="With thanks to">
      <Anchor id="credits">
        <dl className={styles.credits}>
          {models.map(({ id, name, credit, licence }) => (
            <div key={id}>
              <dt>{name}</dt>
              <dd>
                {credit},{" "}
                {LICENCES[licence] ? <OutsideLink to={LICENCES[licence]}>{licence}</OutsideLink> : licence}
              </dd>
            </div>
          ))}
        </dl>
        <p className="quiet">
          Talx fetches these open models from Hugging Face, converted so that they run on your computer.
          Everything else it is built with:{" "}
          <OutsideLink to={`${REPOSITORY}/blob/main/THIRD_PARTY_NOTICES.md`}>third-party notices</OutsideLink>
          .
        </p>
      </Anchor>
    </Section>
  );
}
