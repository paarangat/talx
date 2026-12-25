import { useEffect } from "react";
import type { AppearanceSettings, Theme } from "../lib/bindings";
import { useSettings } from "../lib/queries";

const dark = matchMedia("(prefers-color-scheme: dark)");
const root = document.documentElement;

const showTheme = (theme: Theme) => {
  root.dataset.theme = theme === "system" ? (dark.matches ? "dark" : "light") : theme;
};

/** For the first frame, while the settings are still on their way. */
export const showSystemTheme = () => showTheme("system");

export function applyAppearance({ theme, font, textScale, motion }: AppearanceSettings) {
  showTheme(theme);
  root.dataset.font = font;
  root.dataset.motion = motion;
  // Every size is in rem, so this scales the whole interface.
  root.style.fontSize = textScale === 1 ? "" : `${textScale * 100}%`;
}

/** Follows the settings, and the system while the theme is left to it. */
export function useAppearance() {
  const { appearance } = useSettings().settings;
  useEffect(() => {
    const apply = () => applyAppearance(appearance);
    apply();
    dark.addEventListener("change", apply);
    return () => dark.removeEventListener("change", apply);
  }, [appearance]);
}
