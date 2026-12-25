import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { type AppRef, call, type Style } from "../../lib/ipc";
import { keys } from "../../lib/queries";
import { toast, toastProblem } from "../../ui";

/** Everything here saves itself: it shows at once and is written behind it, in order. */
export function useStyleEdits() {
  const client = useQueryClient();
  const { mutate, mutateAsync } = useMutation({
    mutationFn: (style: Style) => call("save_style", { style }),
    scope: { id: "styles" },
    onError: (error) => {
      toastProblem(error);
      client.invalidateQueries({ queryKey: keys.styles });
    },
  });
  return useMemo(() => {
    const all = () => client.getQueryData<Style[]>(keys.styles) ?? [];
    const show = (next: Style[]) => {
      // An answer that is still on its way would bring the old state back.
      void client.cancelQueries({ queryKey: keys.styles });
      client.setQueryData(keys.styles, next);
    };
    const change = (id: string, patch: Partial<Style>) => {
      const old = all().find((style) => style.id === id);
      if (!old) return;
      const next = { ...old, ...patch };
      show(all().map((style) => (style.id === id ? next : style)));
      mutate(next);
    };
    /** An app belongs to one style: adding it here takes it away elsewhere, and says so. */
    const giveApp = (to: Style, app: AppRef) => {
      const from = all().find(({ apps }) => apps.some(({ id }) => id === app.id));
      const move = (source: Style | undefined, target: Style | undefined) => {
        const now = (style: Style) => all().find(({ id }) => id === style.id)?.apps ?? [];
        if (source) change(source.id, { apps: now(source).filter(({ id }) => id !== app.id) });
        if (target) change(target.id, { apps: [...now(target), app] });
      };
      move(from, to);
      if (from)
        toast(`${app.name} moved here from ${from.name}`, {
          action: { label: "Undo", run: () => move(to, from) },
        });
    };
    /** Answers with the new style, or null after telling why it did not work. */
    const create = async (style: Omit<Style, "id" | "builtIn">) => {
      const saved = await mutateAsync({ ...style, id: "", builtIn: false }).catch(() => null);
      if (saved) await client.invalidateQueries({ queryKey: keys.styles });
      return saved;
    };
    const remove = async (style: Style, onUndo: (again: Style) => void) => {
      show(all().filter(({ id }) => id !== style.id));
      try {
        await call("delete_style", { id: style.id });
        const undo = async () => {
          const again = await create(style);
          if (again) onUndo(again);
        };
        toast(`${style.name} deleted`, { action: { label: "Undo", run: () => void undo() } });
      } catch (error) {
        toastProblem(error);
        client.invalidateQueries({ queryKey: keys.styles });
      }
    };
    return { change, giveApp, create, remove };
  }, [client, mutate, mutateAsync]);
}

/** Text that saves itself a moment after the last key, and in any case when you leave the field. */
export function useDraft(saved: string, save: (text: string) => void) {
  const [value, setValue] = useState(saved);
  const waiting = useRef<{ timer: number; text: string } | null>(null);
  const latest = useRef(save);
  latest.current = save;
  const flush = useCallback(() => {
    if (!waiting.current) return;
    clearTimeout(waiting.current.timer);
    latest.current(waiting.current.text);
    waiting.current = null;
  }, []);
  useEffect(() => flush, [flush]);
  const onChange = (text: string) => {
    setValue(text);
    clearTimeout(waiting.current?.timer);
    waiting.current = { text, timer: window.setTimeout(flush, 500) };
  };
  return { value, onChange, onBlur: flush };
}
