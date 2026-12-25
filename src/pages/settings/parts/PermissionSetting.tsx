import type { Permissions, SystemPane } from "../../../lib/bindings";
import { call } from "../../../lib/ipc";
import { usePermissions } from "../../../lib/queries";
import { Button, toastProblem } from "../../../ui";
import { Good } from "./Good";
import { Setting } from "./Setting";

type Pane = Exclude<SystemPane, "keyboard">;

interface State {
  hint: string;
  /** Missing when all is well. `ask` shows the system's question, `open` its settings. */
  todo?: { label: string; how: "ask" | "open" };
}

const allow = { label: "Allow", how: "ask" } as const;

const TITLES: Record<Pane, string> = {
  microphone: "Permission to hear you",
  typing: "Permission to write into other apps",
  keyListening: "Permission to notice a single key",
};

function stateOf(pane: Pane, { microphone, typing, keyListening }: Permissions): State {
  if (pane === "microphone") {
    if (microphone === "granted") return { hint: "Talx listens only while you dictate." };
    if (microphone === "notAsked") return { hint: "Your system asks you once.", todo: allow };
    return {
      hint: "Talx cannot hear you. The microphone is switched off for it in the system settings.",
      todo: { label: "Open system settings", how: "open" },
    };
  }
  if (pane === "typing") {
    if (typing === "full") return { hint: "Your words appear where the cursor is." };
    if (typing === "limited")
      return {
        hint: "Only in the apps you picked. Anywhere else your words wait on the clipboard.",
        todo: { label: "Pick apps", how: "open" },
      };
    return { hint: "Without it your words wait on the clipboard, and you paste them.", todo: allow };
  }
  if (keyListening) return { hint: "Talx only looks for the key you chose." };
  return { hint: "macOS wants a yes before an app may notice a key on its own.", todo: allow };
}

/** One system permission, kept up to date while you change it in the system settings. */
export function PermissionSetting({ id, pane }: { id: string; pane: Pane }) {
  const { data } = usePermissions();
  if (!data) return null;
  const { hint, todo } = stateOf(pane, data);
  const run = () =>
    call(todo?.how === "ask" ? "request_permission" : "open_system_pane", { pane }).catch(toastProblem);
  return (
    <Setting id={id} title={TITLES[pane]} hint={<span role="status">{hint}</span>}>
      {todo ? <Button onClick={run}>{todo.label}</Button> : <Good>Allowed</Good>}
    </Setting>
  );
}
