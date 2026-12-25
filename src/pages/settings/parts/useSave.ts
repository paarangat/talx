import { useCallback } from "react";
import { useSettings } from "../../../lib/queries";
import { toastProblem } from "../../../ui";

export type Patch = Parameters<ReturnType<typeof useSettings>["update"]>[0];

/**
 * Every change is saved at once. If that fails, `useSettings` puts the old value back and this
 * says why. The answer is whether it worked.
 */
export function useSave() {
  const { settings, update } = useSettings();
  const save = useCallback(
    (patch: Patch) =>
      update(patch).then(
        () => true,
        (error) => {
          toastProblem(error);
          return false;
        },
      ),
    [update],
  );
  return { settings, save };
}
