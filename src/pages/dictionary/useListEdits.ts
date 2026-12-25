import { useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { toast, toastProblem } from "../../ui";

interface Item {
  id: string;
}

/** Saving and deleting in a list that is on screen. `save` and `erase` must be the same functions each time. */
export function useListEdits<T extends Item>(
  queryKey: readonly string[],
  save: (item: T) => Promise<T>,
  erase: (id: string) => Promise<unknown>,
) {
  const client = useQueryClient();
  return useMemo(() => {
    const change = (how: (all: T[]) => T[]) => client.setQueryData<T[]>(queryKey, (all) => all && how(all));
    /** An item with an empty id is created. Rejects with a `Problem`. */
    const keep = async (item: T) => {
      const saved = await save(item);
      change((all) =>
        all.some((old) => old.id === saved.id)
          ? all.map((old) => (old.id === saved.id ? saved : old))
          : [saved, ...all],
      );
      return saved;
    };
    /** Gone at once, back with Undo. */
    const remove = async (item: T, name: string) => {
      await client.cancelQueries({ queryKey });
      change((all) => all.filter((old) => old.id !== item.id));
      try {
        await erase(item.id);
        const undo = () => void keep({ ...item, id: "" }).catch(toastProblem);
        toast(`${name} deleted`, { action: { label: "Undo", run: undo } });
      } catch (error) {
        toastProblem(error);
        client.invalidateQueries({ queryKey });
      }
    };
    return { keep, remove };
  }, [client, queryKey, save, erase]);
}
