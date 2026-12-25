import { useEffect, useState } from "react";
import { call, on } from "../../../lib/ipc";
import { asProblem } from "../../../lib/problems";
import { Button, LivePrint } from "../../../ui";
import styles from "../settings.module.css";
import { Setting } from "./Setting";

/** A level from 0 to 255 that a voice passes and an empty room does not. */
const VOICE = 48;
const PATIENCE = 4000;
/** Nobody wants a microphone that stays open because they went for a coffee. */
const LONGEST = 60_000;

type Hearing = "waiting" | "heard" | "nothing";

const SAYS: Record<Hearing, string> = {
  waiting: "Say something. The line should move.",
  heard: "Talx hears you.",
  nothing: "Talx hears nothing. Speak up, or choose another microphone.",
};

export function MicrophoneTest({ microphone }: { microphone: string | null }) {
  const [testing, setTesting] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [hearing, setHearing] = useState<Hearing>("waiting");
  // biome-ignore lint/correctness/useExhaustiveDependencies: another microphone needs a new test
  useEffect(() => setTesting(false), [microphone]);
  useEffect(() => {
    if (!testing) return;
    setHearing("waiting");
    setProblem(null);
    const stopListening = on("level", (level) => level > VOICE && setHearing("heard"));
    const patience = setTimeout(() => setHearing((now) => (now === "waiting" ? "nothing" : now)), PATIENCE);
    const longest = setTimeout(() => setTesting(false), LONGEST);
    call("test_microphone", { on: true }).catch((error) => {
      setProblem(asProblem(error).message);
      setTesting(false);
    });
    return () => {
      stopListening();
      clearTimeout(patience);
      clearTimeout(longest);
      call("test_microphone", { on: false }).catch(() => {});
    };
  }, [testing]);
  return (
    <Setting
      id="test"
      title="Test it"
      hint={<span role="status">{problem ?? (testing ? SAYS[hearing] : "See whether Talx hears you.")}</span>}
      below={testing && <LivePrint height={72} className={styles.wave} />}
    >
      <Button onClick={() => setTesting(!testing)}>{testing ? "Stop" : "Test"}</Button>
    </Setting>
  );
}
