import { useEffect, useState } from "react";
import { type Hearing, useMicrophoneTest } from "../../../lib/useMicrophoneTest";
import { Button, LivePrint } from "../../../ui";
import styles from "../settings.module.css";
import { Setting } from "./Setting";

/** Nobody wants a microphone that stays open because they went for a coffee. */
const LONGEST = 60_000;

const SAYS: Record<Hearing, string> = {
  waiting: "Say something. The line should move.",
  heard: "Talx hears you.",
  silent: "Talx hears nothing. Speak up, or choose another microphone.",
};

export function MicrophoneTest({ microphone }: { microphone: string | null }) {
  const [testing, setTesting] = useState(false);
  const { hearing, problem } = useMicrophoneTest(testing, "");
  // biome-ignore lint/correctness/useExhaustiveDependencies: another microphone needs a new test
  useEffect(() => setTesting(false), [microphone]);
  useEffect(() => {
    if (problem) setTesting(false);
  }, [problem]);
  useEffect(() => {
    if (!testing) return;
    const longest = setTimeout(() => setTesting(false), LONGEST);
    return () => clearTimeout(longest);
  }, [testing]);
  const says = testing ? SAYS[hearing] : (problem?.message ?? "See whether Talx hears you.");
  return (
    <Setting
      id="test"
      title="Test it"
      hint={<span role="status">{says}</span>}
      below={testing && <LivePrint height={72} className={styles.wave} />}
    >
      <Button onClick={() => setTesting(!testing)}>{testing ? "Stop" : "Test"}</Button>
    </Setting>
  );
}
