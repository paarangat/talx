import { openUrl } from "@tauri-apps/plugin-opener";
import { toastProblem } from "../../ui";

export const inApp = "__TAURI_INTERNALS__" in window;

/** Opens a link from a note in the browser. The app window itself never leaves Talx. */
export function openOutside(address: string) {
  if (!/^(https?|mailto|tel):/i.test(address)) return;
  if (inApp) openUrl(address).catch(toastProblem);
  else window.open(address, "_blank", "noopener");
}
