import { useCallback, useEffect, useRef } from "react";
import { voiceClock, voiceLevels } from "../../lib/voice";
import { useLessMotion } from "../motion";
import { Canvas } from "./Canvas";
import { drawLive, drawPrint, type LiveLook } from "./draw";

interface PrintProps {
  /** Loudness, 0 to 255, 20 a second. */
  levels: number[];
  /** "ink" for what is written, "dye" only while somebody is talking. */
  tone?: "ink" | "dye";
  height: number | string;
  /** Say what it shows when it is not decoration. */
  label?: string;
  /** 0 to 1 while a recording plays. */
  playhead?: number | null;
  className?: string;
}

/** The picture of one recording. */
export function Print({ levels, tone = "ink", height, label, playhead = null, className }: PrintProps) {
  const draw = useCallback(
    (canvas: HTMLCanvasElement) =>
      drawPrint(canvas, levels, { ink: tone === "dye" ? "dye" : "print", playhead }),
    [levels, tone, playhead],
  );
  return <Canvas draw={draw} height={height} label={label} className={className} />;
}

interface LivePrintProps extends LiveLook {
  height: number | string;
  className?: string;
}

/** Your voice as you speak, newest sound at the right. */
export function LivePrint({ height, className, speed, count, right }: LivePrintProps) {
  const box = useRef<HTMLSpanElement>(null);
  const lessMotion = useLessMotion();
  useEffect(() => {
    const canvas = box.current?.querySelector("canvas");
    if (!canvas) return;
    const clock = voiceClock();
    let frame = 0;
    let drawnAt = 0;
    const tick = (now: number) => {
      const at = clock(now);
      // With less motion the line steps four times a second instead of flowing.
      if (!lessMotion || now - drawnAt > 250) {
        drawnAt = now;
        drawLive(canvas, voiceLevels(), at, { speed, count, right });
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [lessMotion, speed, count, right]);
  return (
    <span ref={box} style={{ display: "block" }}>
      <Canvas draw={nothing} height={height} className={className} />
    </span>
  );
}
const nothing = () => {};
