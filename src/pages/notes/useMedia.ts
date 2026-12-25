import { useCallback, useSyncExternalStore } from "react";

/** One column instead of two. The same width as in `Page.module.css`. */
export const NARROW = "(max-width: 640px)";

/** Whether a media query is true now, for what styles alone cannot do. */
export function useMedia(query: string): boolean {
  const watch = useCallback(
    (changed: () => void) => {
      const media = matchMedia(query);
      media.addEventListener("change", changed);
      return () => media.removeEventListener("change", changed);
    },
    [query],
  );
  return useSyncExternalStore(watch, () => matchMedia(query).matches);
}
