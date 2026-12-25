import { Check } from "lucide-react";
import { useReducer, useState } from "react";
import { call } from "../lib/ipc";
import { useMicrophones, usePermissions, useSettings } from "../lib/queries";
import { type Hearing, useMicrophoneTest } from "../lib/useMicrophoneTest";
import { Icon, LivePrint, Select, toastProblem } from "../ui";
import styles from "./Onboarding.module.css";
import { Step } from "./Step";
import type { Way } from "./steps";

const STATUS: Record<Hearing, string> = {
  waiting: "The line moves when Talx hears you.",
  silent: "Talx hears nothing yet. Is this the right microphone?",
  heard: "Talx can hear you",
};

function ChooseMicrophone({ onChosen }: { onChosen: () => void }) {
  const { settings, update } = useSettings();
  const { data: microphones = [] } = useMicrophones();
  if (!microphones.length) return null;
  return (
    <Select
      label="Microphone"
      value={settings.capture.microphone}
      onChange={(microphone) => update({ capture: { microphone } }).then(onChosen, toastProblem)}
      options={[
        { value: null, label: "Same as the system", hint: microphones.find((one) => one.isDefault)?.name },
        ...microphones.map(({ id, name }) => ({ value: id, label: name })),
      ]}
    />
  );
}

/** Step 1: the permission, and the proof that it works. */
export function Microphone({ way }: { way: Way }) {
  const { data: permissions } = usePermissions();
  const [round, testAgain] = useReducer((count: number) => count + 1, 0);
  const [asking, setAsking] = useState(false);
  const allowed = permissions?.microphone === "granted";
  const { data: microphones } = useMicrophones();
  const none = microphones?.length === 0;
  // Plugging one in starts the test again.
  const { hearing, problem } = useMicrophoneTest(
    allowed && !!microphones?.length,
    [round, ...(microphones ?? []).map(({ id }) => id)].join(),
  );
  if (!permissions) return null;

  const ask = () => {
    setAsking(true);
    call("request_permission", { pane: "microphone" }).catch((error) => {
      setAsking(false);
      toastProblem(error);
    });
  };
  const open = () => call("open_system_pane", { pane: "microphone" }).catch(toastProblem);
  const denied = permissions.microphone === "denied";
  return (
    <Step
      way={way}
      title={allowed && !none ? "Say good morning" : "First, Talx needs to hear you"}
      lead="Your voice stays on this computer, unless you choose a cloud service in the next step."
      action={
        allowed
          ? { label: "Continue", run: way.next }
          : denied
            ? { label: "Open system settings", run: open }
            : { label: "Allow microphone", run: ask, busy: asking }
      }
      skip={
        allowed
          ? undefined
          : "Talx cannot write anything until it may hear you. You can allow it later in Settings."
      }
    >
      <LivePrint height="8rem" speed={110} count={5} />
      <div className={styles.under}>
        <p role="status" className={styles.status}>
          {allowed && hearing === "heard" && !problem && <Icon of={Check} />}
          {denied
            ? "The microphone is switched off for Talx. Switch it on in the system settings, then come back here."
            : allowed
              ? none
                ? "This computer has no microphone yet. Plug one in, or go on and do it later."
                : (problem?.message ?? STATUS[hearing])
              : "Your system asks you once. Talx listens only while you dictate."}
        </p>
        {allowed && <ChooseMicrophone onChosen={testAgain} />}
      </div>
    </Step>
  );
}
