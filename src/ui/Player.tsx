import { convertFileSrc } from "@tauri-apps/api/core";
import { Pause, Play } from "lucide-react";
import { type KeyboardEvent, type PointerEvent, useEffect, useRef, useState } from "react";
import { clock } from "../lib/format";
import { call } from "../lib/ipc";
import { Icon } from "./Icon";
import styles from "./Player.module.css";
import { Print } from "./print/Print";
import { toast, toastProblem } from "./Toast";

const inApp = "__TAURI_INTERNALS__" in window;

export interface PlayerProps {
  /** A dictation or a note recording. */
  id: string;
  levels: number[];
  durationMs: number;
  /** Without sound only the print is shown. */
  hasAudio: boolean;
  height?: number;
}

/** One recording: play, the print to click in, and the time. */
export function Player({ id, levels, durationMs, hasAudio, height = 72 }: PlayerProps) {
  const audio = useRef<HTMLAudioElement | null>(null);
  const [playing, setPlaying] = useState(false);
  const [at, setAt] = useState(0); // seconds
  const length = Math.max(0.1, durationMs / 1000);

  useEffect(() => () => audio.current?.pause(), []);
  useEffect(() => {
    if (!playing) return;
    let frame = requestAnimationFrame(function follow() {
      setAt(audio.current?.currentTime ?? 0);
      frame = requestAnimationFrame(follow);
    });
    return () => cancelAnimationFrame(frame);
  }, [playing]);

  /** The file is opened on the first press, not for every page that shows a recording. */
  async function load() {
    if (audio.current) return audio.current;
    const path = await call("recording_path", { id });
    if (!path) return null;
    const sound = new Audio(inApp ? convertFileSrc(path) : path);
    sound.onplay = () => setPlaying(true);
    sound.onpause = () => setPlaying(false);
    sound.onended = () => setAt(0);
    audio.current = sound;
    return sound;
  }
  async function toggle() {
    if (playing) return audio.current?.pause();
    const sound = await load();
    if (!sound) return toast("This recording is no longer on this computer.", { kind: "problem" });
    sound.currentTime = at;
    await sound.play();
  }
  function seek(seconds: number) {
    const to = Math.max(0, Math.min(length, seconds));
    setAt(to);
    if (audio.current) audio.current.currentTime = to;
  }
  const seekTo = (event: PointerEvent<HTMLElement>) => {
    const { left, width } = event.currentTarget.getBoundingClientRect();
    seek(((event.clientX - left) / width) * length);
  };
  const keys = (event: KeyboardEvent) => {
    const to = {
      ArrowRight: at + 2,
      ArrowUp: at + 2,
      ArrowLeft: at - 2,
      ArrowDown: at - 2,
      Home: 0,
      End: length,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    seek(to);
  };

  const print = <Print levels={levels} height={height} playhead={at ? at / length : null} />;
  if (!hasAudio) return print;
  return (
    <div className={styles.player}>
      <button
        type="button"
        className={styles.go}
        aria-label={playing ? "Pause" : "Play recording"}
        onClick={() => toggle().catch(toastProblem)}
      >
        <Icon of={playing ? Pause : Play} big />
      </button>
      <div
        role="slider"
        tabIndex={0}
        aria-label="Position in the recording"
        aria-valuemin={0}
        aria-valuemax={Math.round(length)}
        aria-valuenow={Math.round(at)}
        aria-valuetext={`${clock(at)} of ${clock(length)}`}
        className={styles.trace}
        onPointerDown={(event) => {
          event.currentTarget.setPointerCapture(event.pointerId);
          seekTo(event);
        }}
        onPointerMove={(event) => event.buttons === 1 && seekTo(event)}
        onKeyDown={keys}
      >
        {print}
      </div>
      <span className={styles.time}>{clock(at || Math.max(1, Math.round(length)))}</span>
    </div>
  );
}
