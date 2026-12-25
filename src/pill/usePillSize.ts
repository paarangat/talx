import { type RefObject, useLayoutEffect, useState } from "react";
import { call } from "../lib/ipc";

/** Free space around the pill inside its window, for the shadow. Same as `--room` in the styles. */
export const ROOM = 10;
/** A little longer than the pill takes to shrink. */
const SHRINK_MS = 200;

export interface Size {
  width: number;
  height: number;
}

const largest = (a: Size, b: Size): Size => ({
  width: Math.max(a.width, b.width),
  height: Math.max(a.height, b.height),
});
const same = (a: Size | null, b: Size) => a?.width === b.width && a.height === b.height;

/**
 * Keeps the window exactly as large as the pill, because a transparent window still swallows the
 * clicks meant for the app below. The window grows before the pill does and shrinks after it, so
 * nothing is ever cut off. Returns the size the pill should have now.
 */
export function usePillSize(content: RefObject<HTMLElement | null>): Size | null {
  const [size, setSize] = useState<Size | null>(null);
  useLayoutEffect(() => {
    const element = content.current;
    if (!element) return;
    let wanted: Size | null = null;
    let window: Size | null = null;
    let later: ReturnType<typeof setTimeout> | undefined;

    const resizeWindow = (to: Size) => {
      if (same(window, to)) return;
      window = to;
      // Without a window of the right size the pill is cut off, which nobody can act on.
      return call("pill_size", { width: to.width + 2 * ROOM, height: to.height + 2 * ROOM }).catch(() => {});
    };
    const follow = async () => {
      const box = element.getBoundingClientRect();
      const next = { width: Math.ceil(box.width), height: Math.ceil(box.height) };
      if (same(wanted, next)) return;
      wanted = next;
      clearTimeout(later);
      await resizeWindow(window ? largest(window, next) : next);
      // Something else is shown by now, and that call takes it from here.
      if (wanted !== next) return;
      setSize(next);
      if (!same(window, next)) later = setTimeout(() => resizeWindow(next), SHRINK_MS);
    };

    follow();
    const watcher = new ResizeObserver(follow);
    watcher.observe(element);
    return () => {
      watcher.disconnect();
      clearTimeout(later);
    };
  }, [content]);
  return size;
}
