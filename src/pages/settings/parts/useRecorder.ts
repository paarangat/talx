import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { call } from "../../../lib/ipc";
import { asProblem } from "../../../lib/problems";
import { shortcutFromEvent, singleKeyFromEvent } from "../../../lib/shortcut";
import type { ShortcutAction } from "./keys";

const held = ({ metaKey, ctrlKey, altKey, shiftKey }: KeyboardEvent) =>
  [metaKey && "Cmd", ctrlKey && "Ctrl", altKey && "Alt", shiftKey && "Shift"].filter(Boolean) as string[];

/** Listens for a new shortcut while it is on the page. `done` gets the keys, or null for "leave it". */
export function useRecorder(action: ShortcutAction, done: (keys: string | null) => void) {
  /** What is down now, or the last try that did not work. */
  const [pressed, setPressed] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const alone = useRef<string | null>(null);
  const tries = useRef(0);
  const leave = useRef(done);
  useEffect(() => {
    leave.current = done;
  });

  useEffect(() => {
    // Or the old shortcut would start a dictation while you press it.
    const pause = (paused: boolean) => call("pause_shortcuts", { paused }).catch(() => {});
    const giveUp = () => leave.current(null);
    pause(true);
    addEventListener("blur", giveUp);
    return () => {
      removeEventListener("blur", giveUp);
      pause(false);
    };
  }, []);

  const choose = async (keys: string) => {
    const mine = ++tries.current;
    setPressed(keys);
    setProblem(null);
    try {
      const answer = keys ? await call("check_shortcut", { action, keys }) : { ok: true, reason: null };
      if (mine !== tries.current) return;
      if (answer.ok) leave.current(keys);
      else setProblem(answer.reason ?? "These keys cannot be used.");
    } catch (error) {
      if (mine === tries.current) setProblem(asProblem(error).message);
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const modifiers = held(event);
    // Tab moves on, as everywhere: nobody gets stuck in here.
    if (event.code === "Tab" && modifiers.every((one) => one === "Shift")) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.repeat) return;
    if (!modifiers.length && event.code === "Escape") return leave.current(null);
    if (!modifiers.length && event.code === "Backspace") return void choose("");
    const keys = shortcutFromEvent(event.nativeEvent);
    alone.current = !keys && modifiers.length === 1 ? singleKeyFromEvent(event.nativeEvent) : null;
    if (keys) return void choose(keys);
    setProblem(null);
    setPressed([...modifiers, ""].join("+"));
  };

  const onKeyUp = (event: KeyboardEvent) => {
    const single = singleKeyFromEvent(event.nativeEvent);
    if (single && single === alone.current) choose(single);
    // Half a shortcut disappears as you let go; one that was refused stays next to the reason.
    else setPressed((now) => (now.endsWith("+") ? held(event).concat("").join("+") : now));
    alone.current = null;
  };

  return { pressed, problem, choose, onKeyDown, onKeyUp };
}
