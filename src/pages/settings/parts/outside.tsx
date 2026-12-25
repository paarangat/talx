import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { ReactNode } from "react";
import { toastProblem } from "../../../ui";

// The web browser and the file windows of the system. In a plain browser, where the interface
// runs on example data, there are none, so a made-up path stands in for the answer.

const inApp = "__TAURI_INTERNALS__" in window;

export const REPOSITORY = "https://github.com/paarangat/talx";

export function openLink(url: string) {
  if (inApp) openUrl(url).catch(toastProblem);
  else window.open(url, "_blank", "noopener");
}

export function OutsideLink({ to, children }: { to: string; children: ReactNode }) {
  return (
    <a
      className="link"
      href={to}
      onClick={(event) => {
        event.preventDefault();
        openLink(to);
      }}
    >
      {children}
    </a>
  );
}

const FILES = [{ name: "Talx", extensions: ["json"] }];

export const askWhereToSave = async (name: string): Promise<string | null> =>
  inApp ? save({ defaultPath: name, filters: FILES }) : `/example/${name}`;

export const askForFile = async (): Promise<string | null> =>
  inApp ? open({ filters: FILES }) : "/example/Talx.json";

export const askForFolder = async (): Promise<string | null> =>
  inApp ? open({ directory: true }) : "/example/Notes";
