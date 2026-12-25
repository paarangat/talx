import type { Platform } from "./bindings";

/** What the page was asked to pretend, only in a browser: `?platform=windows&theme=dark`. */
export const pretend = new URLSearchParams("__TAURI_INTERNALS__" in window ? "" : location.search);

function detect(): Platform {
  const wanted = pretend.get("platform");
  if (wanted === "macos" || wanted === "windows" || wanted === "linux") return wanted;
  if (/Mac/.test(navigator.userAgent)) return "macos";
  return /Windows/.test(navigator.userAgent) ? "windows" : "linux";
}

/** Known before the first paint, so nothing jumps when the app answers. */
export const platform = detect();

/** The key that goes with K, Z and friends. */
export const hasMod = (event: { metaKey: boolean; ctrlKey: boolean }) =>
  platform === "macos" ? event.metaKey : event.ctrlKey;
