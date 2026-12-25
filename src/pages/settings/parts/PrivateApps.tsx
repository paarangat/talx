import { useState } from "react";
import { useRunningApps } from "../../../lib/queries";
import { Button } from "../../../ui";
import { CheckDialog, toggled } from "./CheckDialog";
import { listed } from "./languages";
import { Setting } from "./Setting";
import { useSave } from "./useSave";

/** For an app that is closed now: "com.apple.Notes" and "notes.exe" are close enough to a name. */
const guess = (id: string) => (id.endsWith(".exe") ? id.slice(0, -4) : (id.split(".").at(-1) ?? id));

export function PrivateApps() {
  const { settings, save } = useSave();
  const { data: running = [] } = useRunningApps();
  const [open, setOpen] = useState(false);
  const { privateApps } = settings.privacy;
  const nameOf = (id: string) => running.find((app) => app.id === id)?.name ?? guess(id);
  const ids = new Set([...privateApps, ...running.map(({ id }) => id)]);
  const items = [...ids]
    .map((id) => ({ id, label: nameOf(id) }))
    .sort((a, b) => a.label.localeCompare(b.label));
  return (
    <Setting
      id="private-apps"
      title="Never keep anything from"
      hint={privateApps.length ? listed(privateApps.map(nameOf)) : "Pick apps where what you say is private."}
    >
      <Button aria-label="Choose apps" onClick={() => setOpen(true)}>
        Choose
      </Button>
      <CheckDialog
        open={open}
        onClose={() => setOpen(false)}
        title="Never keep anything from"
        lead="What you say in these apps is written there and nowhere else. An app has to be open to appear here."
        searchLabel="Find an app"
        nothing="No open app has this name. Open it and come back."
        items={items}
        chosen={privateApps}
        onToggle={(id) => save({ privacy: { privateApps: toggled(privateApps, id) } })}
      />
    </Setting>
  );
}
