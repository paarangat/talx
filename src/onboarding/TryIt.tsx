import { Mic, Square } from "lucide-react";
import type { ReactNode } from "react";
import { call } from "../lib/ipc";
import { platform } from "../lib/platform";
import {
  isListening,
  isWriting,
  useAppInfo,
  useModels,
  usePermissions,
  useProviders,
  useSession,
  useSettings,
} from "../lib/queries";
import { isSingleKey } from "../pages/settings/parts/keys";
import { PermissionSetting } from "../pages/settings/parts/PermissionSetting";
import { ShortcutSetting } from "../pages/settings/parts/ShortcutSetting";
import { Button, Keys, LivePrint, MarkedText, toastProblem } from "../ui";
import styles from "./Onboarding.module.css";
import { Step } from "./Step";
import type { StepName, Way } from "./steps";
import { useHoldKeys } from "./useHoldKeys";
import { usePractice } from "./usePractice";
import { Download, isComing } from "./Voice";

/** Shorter than this is a tap: Talx goes on listening until you press again. As in the app. */
const TAP_MS = 300;

const start = () => call("start_dictation", { mode: "practice", noteId: null }).catch(toastProblem);
const stop = () => call("stop_dictation").catch(toastProblem);

/** Where you talk and see what becomes of it. */
function Field() {
  const session = useSession();
  const outcome = usePractice();
  const talking = isListening(session);
  const { live } = session;
  let shown: ReactNode = <span className="quiet">Your words appear here.</span>;
  if (talking) shown = live && `${live.settled} ${live.moving}`;
  else if (isWriting(session)) shown = <span className="quiet">Writing</span>;
  else if (outcome) shown = "marks" in outcome ? <MarkedText marks={outcome.marks} show /> : outcome.trouble;
  const tidied = outcome && "marks" in outcome && outcome.marks.some((mark) => mark.kind !== "same");
  return (
    <>
      <div className={styles.field}>
        {/* Live words are not read out: they would talk over the speaker. */}
        <p className="selectable" dir="auto" aria-live={talking ? "off" : "polite"}>
          {shown}
        </p>
        <div className={styles.controls}>
          <div className={styles.voice}>{talking && <LivePrint height="2.5rem" />}</div>
          {talking ? (
            <Button kind="dye" icon={Square} onClick={stop}>
              Stop
            </Button>
          ) : (
            <Button icon={Mic} onClick={start}>
              Start talking
            </Button>
          )}
        </div>
      </div>
      {tidied && (
        <p className={styles.note}>Crossed out is what you said and Talx left out. Underlined is new.</p>
      )}
    </>
  );
}

/** Another app may answer to the same keys, and no system tells. So they can be changed right here. */
function Shortcut() {
  const { dictate } = useSettings().settings.shortcuts;
  const { data: info } = useAppInfo();
  if (!info?.globalShortcuts) return null;
  return (
    <div className={styles.keys}>
      <ShortcutSetting
        id="talk"
        action="dictate"
        title="Your shortcut"
        hint="Does another app open instead? Choose other keys."
      />
      {platform === "macos" && isSingleKey(dictate) && (
        <PermissionSetting id="key-listening" pane="keyListening" />
      )}
    </div>
  );
}

function Missing({ title, children, step, label, way }: MissingProps) {
  return (
    <div className={styles.missing}>
      <p className={styles.missingTitle}>{title}</p>
      <p className="quiet">{children}</p>
      <Button onClick={() => way.goTo(step)}>{label}</Button>
    </div>
  );
}
interface MissingProps {
  title: string;
  children: ReactNode;
  step: StepName;
  label: string;
  way: Way;
}

/** Step 4: the whole thing once, for real. Nothing said here is kept. */
export function TryIt({ way }: { way: Way }) {
  const { shortcuts, speech } = useSettings().settings;
  const talking = isListening(useSession());
  const { data: permissions } = usePermissions();
  const { data: models } = useModels();
  const { data: providers } = useProviders();

  const model = models?.find(({ id }) => id === speech.localModel);
  const deaf = permissions?.microphone !== "granted";
  const speechless =
    speech.place === "device"
      ? model?.state !== "ready"
      : !providers?.find(({ id }) => id === speech.cloudProvider)?.hasKey;
  const ready = !deaf && !speechless;
  useHoldKeys(
    ready ? shortcuts.dictate : "",
    () => (talking ? stop() : start()),
    (held) => held > TAP_MS && stop(),
  );
  if (!permissions || !models || !providers) return null;

  let stage = <Field />;
  if (deaf)
    stage = (
      <Missing title="Talx cannot hear you yet" step="microphone" label="Allow the microphone" way={way}>
        It needs your permission to use the microphone.
      </Missing>
    );
  else if (speechless && speech.place === "device" && model && isComing(model))
    stage = (
      <div className={styles.missing}>
        <p className={styles.missingTitle}>The voice model is on its way</p>
        <p className="quiet">
          You can try Talx here as soon as it has arrived, or finish now and look around.
        </p>
        <Download model={model} />
      </div>
    );
  else if (speechless)
    stage = (
      <Missing title="Talx has no voice model yet" step="voice" label="Get the voice model" way={way}>
        Without one it cannot turn speech into words.
      </Missing>
    );
  return (
    <Step
      way={way}
      title="Try it"
      lead={
        shortcuts.dictate ? (
          <span className={styles.shortcut} data-lit={talking || undefined}>
            Hold <Keys keys={shortcuts.dictate} />, say what you are doing today, and let go.
          </span>
        ) : (
          "Press the button, say what you are doing today, and press it again."
        )
      }
      action={{ label: "Finish", run: way.next }}
    >
      {stage}
      <Shortcut />
    </Step>
  );
}
