import { type MouseEvent, useSyncExternalStore } from "react";

// Addresses are plain words after the hash: "home", "home/<id>", "notes/<id>", "settings/voice".
// The same words arrive from the app in `Navigate` events.

const HOME = "home";
let moved = false;

export const currentPath = () => decodeURI(location.hash.replace(/^#\/?/, "")) || HOME;

export function usePath(): string {
  return useSyncExternalStore((changed) => {
    addEventListener("hashchange", changed);
    return () => removeEventListener("hashchange", changed);
  }, currentPath);
}

export const href = (path: string) => `#/${encodeURI(path)}`;

export function go(path: string, { replace = false } = {}) {
  if (path === currentPath()) return;
  moved = true;
  if (!replace) location.hash = href(path);
  else {
    history.replaceState(null, "", href(path));
    dispatchEvent(new HashChangeEvent("hashchange"));
  }
}

/** Props for an `<a>`: a real link for screen readers and the middle mouse button, no reload. */
export const link = (path: string) => ({
  href: href(path),
  onClick: (event: MouseEvent) => {
    if (event.metaKey || event.ctrlKey || event.button) return;
    event.preventDefault();
    go(path);
  },
});

/** False until the first navigation: at launch the focus stays where the system put it. */
export const hasNavigated = () => moved;
