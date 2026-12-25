import { CircleAlert } from "lucide-react";
import type { Problem } from "../../lib/bindings";
import { problemAction } from "../../lib/problems";
import { useModels, usePermissions, useSettings } from "../../lib/queries";
import { Button, Icon } from "../../ui";
import styles from "./Home.module.css";

/** The one thing that keeps Talx from working right now, if any. */
function useMissing(): Problem | null {
  const { speech } = useSettings().settings;
  const { data: permissions } = usePermissions();
  const { data: models } = useModels();
  if (permissions?.microphone === "denied")
    return { kind: "microphoneDenied", message: "The microphone is switched off for Talx.", action: null };
  if (speech.place === "device" && models && !models.some((model) => model.state === "ready")) {
    const coming = models.some((model) => model.state === "downloading" || model.state === "checking");
    return coming
      ? {
          kind: "modelMissing",
          message: "The voice model is on its way. You can talk as soon as it is here.",
          action: "See the download",
        }
      : { kind: "modelMissing", message: "Talx needs a voice model before it can write.", action: null };
  }
  if (permissions?.typing === "none")
    return {
      kind: "pasteBlocked",
      message: "Talx may not paste into other apps yet. Until then, your text goes to the clipboard.",
      action: null,
    };
  return null;
}

export function Setup() {
  const missing = useMissing();
  if (!missing) return null;
  const fix = problemAction(missing);
  return (
    <div className={styles.setup}>
      <Icon of={CircleAlert} big />
      <p>{missing.message}</p>
      {fix && <Button onClick={fix.run}>{fix.label}</Button>}
    </div>
  );
}
