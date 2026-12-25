import { useCallback, useEffect, useRef, useState } from "react";

/**
 * For text and sliders: shows every keystroke, saves after a short rest, and when the page is
 * left. Gives back what to show, how to change it and how to save right now.
 */
export function useDraft<T>(saved: T, save: (value: T) => unknown, rest = 500) {
  const [draft, setDraft] = useState<{ value: T } | null>(null);
  const waiting = useRef<{ value: T } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const latestSave = useRef(save);
  useEffect(() => {
    latestSave.current = save;
  });
  const flush = useCallback(() => {
    clearTimeout(timer.current);
    const last = waiting.current;
    if (!last) return;
    waiting.current = null;
    // The draft stays until the settings have caught up, or the cursor would jump.
    Promise.resolve(latestSave.current(last.value)).then(() =>
      setDraft((now) => (now?.value === last.value ? null : now)),
    );
  }, []);
  useEffect(() => flush, [flush]);
  const change = (value: T) => {
    waiting.current = { value };
    setDraft({ value });
    clearTimeout(timer.current);
    timer.current = setTimeout(flush, rest);
  };
  return [draft ? draft.value : saved, change, flush] as const;
}
