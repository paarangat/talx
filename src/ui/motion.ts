import { useSyncExternalStore } from "react";

const query = "(prefers-reduced-motion: reduce)";

/** True when either the system or the setting asks for less movement. */
export const lessMotion = () =>
  document.documentElement.dataset.motion === "reduced" || matchMedia(query).matches;

export function useLessMotion() {
  return useSyncExternalStore((changed) => {
    const system = matchMedia(query);
    const setting = new MutationObserver(changed);
    system.addEventListener("change", changed);
    setting.observe(document.documentElement, { attributeFilter: ["data-motion"] });
    return () => {
      system.removeEventListener("change", changed);
      setting.disconnect();
    };
  }, lessMotion);
}
