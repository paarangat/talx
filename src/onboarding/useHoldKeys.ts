import { useEffect, useRef } from "react";
import { shortcutFromEvent } from "../lib/shortcut";

/**
 * The shortcut while this window is in front and the system did not take the keys for Talx first.
 * When it did, the page never sees them and the app starts listening by itself.
 */
export function useHoldKeys(keys: string, onDown: () => void, onUp: (heldMs: number) => void) {
  const act = useRef({ onDown, onUp });
  act.current = { onDown, onUp };
  useEffect(() => {
    let since = 0;
    const down = (event: KeyboardEvent) => {
      if (shortcutFromEvent(event) !== keys) return;
      event.preventDefault();
      if (since || event.repeat) return;
      since = event.timeStamp;
      act.current.onDown();
    };
    const up = (event: Event) => {
      if (!since) return;
      event.preventDefault();
      const held = event.timeStamp - since;
      since = 0;
      act.current.onUp(held);
    };
    addEventListener("keydown", down);
    addEventListener("keyup", up);
    // Somebody who switches to another app never lets go of the keys here.
    addEventListener("blur", up);
    return () => {
      removeEventListener("keydown", down);
      removeEventListener("keyup", up);
      removeEventListener("blur", up);
    };
  }, [keys]);
}
