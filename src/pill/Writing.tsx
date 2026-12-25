import { X } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../lib/ipc";
import { voiceLevels } from "../lib/voice";
import { Icon } from "../ui/Icon";
import { useLessMotion } from "../ui/motion";
import { Canvas } from "../ui/print/Canvas";
import { drawSetting } from "../ui/print/draw";
import styles from "./Pill.module.css";
import { Round } from "./Round";

/** Writing takes a second. When it takes this long, there has to be a way out. */
const SLOW_MS = 6000;

/** What was just said sets from the live colour to copper, fast at first. Nobody knows how long it will take. */
function SettingPrint() {
  const lessMotion = useLessMotion();
  const done = useRef(0);
  const draw = useCallback((canvas: HTMLCanvasElement) => {
    drawSetting(canvas, voiceLevels(), done.current);
  }, []);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const canvas = box.current?.querySelector("canvas");
    if (!canvas) return;
    if (lessMotion) {
      done.current = 0.5;
      return draw(canvas);
    }
    let start = 0;
    let frame = requestAnimationFrame(function step(now) {
      start ||= now;
      done.current = 1 - Math.exp((start - now) / 1200);
      if (done.current > 0.98) done.current = 1;
      else frame = requestAnimationFrame(step);
      draw(canvas);
    });
    return () => cancelAnimationFrame(frame);
  }, [draw, lessMotion]);
  return (
    <span ref={box} className={styles.setting}>
      <Canvas draw={draw} height="100%" />
    </span>
  );
}

/** The recording is over and the words are on their way. */
export function Writing({ phase }: { phase: "hearing" | "tidying" }) {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setSlow(true), SLOW_MS);
    return () => clearTimeout(timer);
  }, []);
  return (
    <div className={styles.writing} data-slow={slow || undefined}>
      <SettingPrint />
      <span className={styles.doing}>
        {slow ? "Still writing" : phase === "tidying" ? "Tidying" : "Writing"}
      </span>
      {slow && (
        <Round label="Cancel" onClick={() => call("cancel_dictation")}>
          <Icon of={X} />
        </Round>
      )}
    </div>
  );
}
