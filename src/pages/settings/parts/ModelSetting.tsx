import { Ellipsis, Trash2 } from "lucide-react";
import type { LocalModel } from "../../../lib/bindings";
import { size } from "../../../lib/format";
import { call } from "../../../lib/ipc";
import { Button, IconButton, Menu, Progress, toast, toastProblem } from "../../../ui";
import { Good } from "./Good";
import { Setting } from "./Setting";

const SAID: Record<LocalModel["state"], string> = {
  absent: "Not downloaded",
  downloading: "Downloading",
  checking: "Checking the file",
  ready: "Ready to use",
  broken: "Damaged",
};

function facts({ sizeBytes, languageNote, secondsPerMinute }: LocalModel) {
  const speed = secondsPerMinute
    ? ` ${Math.max(1, Math.round(secondsPerMinute))}\u00a0s per minute of speech.`
    : "";
  return `${size(sizeBytes)}. ${languageNote}.${speed}`;
}

interface ModelSettingProps {
  model: LocalModel;
  inUse: boolean;
  onUse: () => void;
  /** After a press on "Download". */
  onDownload: () => void;
}

/** One voice model: what it is good for, and the one thing to do with it now. */
export function ModelSetting({ model, inUse, onUse, onDownload }: ModelSettingProps) {
  const { id, name, state, sizeBytes, downloadedBytes, recommended } = model;
  const begun = state === "absent" && downloadedBytes > 0;
  const download = () => {
    onDownload();
    call("download_model", { id }).catch(toastProblem);
  };
  const remove = () =>
    call("delete_model", { id }).then(
      () => toast(`${name} was deleted. You can download it again.`),
      toastProblem,
    );
  return (
    <Setting
      id={id}
      title={name}
      hint={
        <>
          {recommended && "Recommended. "}
          {state === "broken" ? "The file is damaged. Download it again." : model.blurb}
          <br />
          {begun ? `Stopped at ${size(downloadedBytes)} of ${size(sizeBytes)}.` : facts(model)}
        </>
      }
      below={
        state === "downloading" && (
          <Progress
            value={downloadedBytes / sizeBytes}
            label={`Download of ${name}`}
            detail={`${size(downloadedBytes)} of ${size(sizeBytes)}`}
          />
        )
      }
    >
      {state === "ready" && inUse && <Good>In use</Good>}
      {state === "ready" && !inUse && (
        <>
          <Menu
            label={`More for ${name}`}
            trigger={<IconButton icon={Ellipsis} label={`More for ${name}`} />}
            items={[
              { label: `Delete and free ${size(sizeBytes)}`, icon: Trash2, danger: true, onSelect: remove },
            ]}
          />
          <Button aria-label={`Use ${name}`} onClick={onUse}>
            Use
          </Button>
        </>
      )}
      {(state === "absent" || state === "broken") && (
        <Button aria-label={`${begun ? "Continue" : "Download"} ${name}`} onClick={download}>
          {begun ? "Continue" : "Download"}
        </Button>
      )}
      {state === "downloading" && (
        <Button
          kind="quiet"
          aria-label={`Cancel the download of ${name}`}
          onClick={() => call("cancel_download", { id }).catch(toastProblem)}
        >
          Cancel
        </Button>
      )}
      {state === "checking" && <span className="quiet">Checking the file</span>}
      <span role="status" className="sr">
        {SAID[state]}
      </span>
    </Setting>
  );
}
