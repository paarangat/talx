import { Check, CircleAlert } from "lucide-react";
import type { ReactNode } from "react";
import type { AppInfo, Permissions } from "../lib/bindings";
import { call } from "../lib/ipc";
import { platform } from "../lib/platform";
import { useAppInfo, usePermissions } from "../lib/queries";
import { Button, CopyButton, Icon, Keys, Row, toastProblem } from "../ui";
import styles from "./Onboarding.module.css";
import { Step } from "./Step";
import type { Way } from "./steps";

const open = () => call("open_system_pane", { pane: "typing" }).catch(toastProblem);

const Good = ({ children }: { children: string }) => (
  <span className={styles.good}>
    <Icon of={Check} />
    {children}
  </span>
);

const HOW = {
  /** Since macOS 27.3 there is a choice between some apps and all of them. */
  choice: [
    "Open the system settings, press + and add Talx.",
    "Choose “Override System Protections”. With “Choose Apps”, Talx types only into the apps you pick.",
  ],
  list: ["Open the system settings.", "Find Talx in the list and switch it on."],
};

function Mac({ way, typing, choice }: { way: Way; typing: Permissions["typing"]; choice: boolean }) {
  const ask = async () => {
    try {
      // Asking puts Talx on the list; only the settings let you say yes.
      await call("request_permission", { pane: "typing" });
      await open();
    } catch (error) {
      toastProblem(error);
    }
  };
  const none = typing === "none";
  let state: ReactNode;
  if (typing === "full")
    state = (
      <Row title="Talx can type for you" hint="Your words appear where the cursor is, in every app.">
        <Good>Allowed</Good>
      </Row>
    );
  else if (typing === "limited")
    state = (
      <Row
        title="Talx can type into the apps you picked"
        hint={
          <>
            Anywhere else your words wait on the clipboard, and you press <Keys keys="Cmd+V" />. To change
            that, choose “Override System Protections” for Talx.
          </>
        }
      >
        <Button onClick={open}>Open system settings</Button>
      </Row>
    );
  else
    state = (
      <>
        <ol className={styles.todo}>
          {[...HOW[choice ? "choice" : "list"], "Come back here. Talx notices by itself."].map((text) => (
            <li key={text}>{text}</li>
          ))}
        </ol>
        <p className={styles.status}>
          <Icon of={CircleAlert} />
          Not allowed yet
        </p>
        <p className={styles.note}>
          Is Talx switched on already? After an update macOS wants it once more. Press the button below, then
          switch it on again.
        </p>
      </>
    );
  return (
    <Step
      way={way}
      title="Let Talx type for you"
      lead="macOS wants your yes for this, so that your words can land where the cursor is."
      action={none ? { label: "Open system settings", run: ask } : { label: "Continue", run: way.next }}
      skip={none ? "your words wait on the clipboard, and you paste them yourself." : undefined}
    >
      <div role="status">{state}</div>
    </Step>
  );
}

/** The command that starts and stops Talx from the keyboard settings of the desktop. */
const COMMAND = "talx toggle";

function Linux({ way, info, typing }: { way: Way; info: AppInfo; typing: Permissions["typing"] }) {
  return (
    <Step
      way={way}
      title="Talx on your desktop"
      lead={`You use ${info.system}. This is how Talx works there.`}
      action={{ label: "Continue", run: way.next }}
    >
      {info.globalShortcuts ? (
        <Row title="The shortcut" hint="It works while you are in any other app.">
          <Good>Ready</Good>
        </Row>
      ) : (
        <Row
          title="The shortcut needs your help"
          hint={
            <>
              Your desktop keeps shortcuts to itself. In its keyboard settings, add one that runs{" "}
              <code className="selectable">{COMMAND}</code>. Press it once to talk and once more to stop.
            </>
          }
        >
          <CopyButton text={COMMAND} aria-label="Copy the command" />
          <Button onClick={() => call("open_system_pane", { pane: "keyboard" }).catch(toastProblem)}>
            Open keyboard settings
          </Button>
        </Row>
      )}
      {typing === "none" ? (
        <Row
          title="You paste the words"
          hint={
            <>
              This desktop does not let apps type. Your words go to the clipboard, and you press{" "}
              <Keys keys="Ctrl+V" />.
            </>
          }
        />
      ) : (
        <Row title="Typing for you" hint="Your words appear where the cursor is.">
          <Good>Ready</Good>
        </Row>
      )}
    </Step>
  );
}

/** Step 3: getting the words into other apps. Windows has nothing to ask and skips it. */
export function Typing({ way }: { way: Way }) {
  const { data: permissions } = usePermissions();
  const { data: info } = useAppInfo();
  if (!permissions || !info) return null;
  return platform === "macos" ? (
    <Mac way={way} typing={permissions.typing} choice={info.newPastePermission} />
  ) : (
    <Linux way={way} info={info} typing={permissions.typing} />
  );
}
