import { useQueryClient } from "@tanstack/react-query";
import { Download, Upload, X } from "lucide-react";
import { useState } from "react";
import { plural } from "../../lib/format";
import { call, type ImportReport } from "../../lib/ipc";
import { keys } from "../../lib/queries";
import { Button, IconButton, toast, toastProblem } from "../../ui";
import styles from "./Dictionary.module.css";
import { askForList, askWhereToSave } from "./files";

/** Bringing words in from a file. The result stays on the page until it is put away. */
export function useImport() {
  const client = useQueryClient();
  const [report, setReport] = useState<ImportReport | null>(null);
  const [busy, setBusy] = useState(false);
  const start = async () => {
    try {
      const path = await askForList();
      if (!path) return;
      setBusy(true);
      setReport(await call("import_words", { path }));
      await client.invalidateQueries({ queryKey: keys.words });
    } catch (error) {
      toastProblem(error);
    } finally {
      setBusy(false);
    }
  };
  return { report, busy, start, close: () => setReport(null) };
}

export function ImportButton({ busy, onClick }: { busy: boolean; onClick: () => void }) {
  return (
    <Button icon={Download} busy={busy} onClick={onClick}>
      Import
    </Button>
  );
}

async function saveList() {
  try {
    const path = await askWhereToSave("talx-dictionary.csv");
    if (!path) return;
    await call("export_words", { path });
    toast("Dictionary saved");
  } catch (error) {
    toastProblem(error);
  }
}

export const ExportButton = () => (
  <Button icon={Upload} onClick={saveList}>
    Export
  </Button>
);

function result({ added, skipped }: ImportReport) {
  const there = skipped === 1 ? "1 was already there" : `${skipped} were already there`;
  if (added) return `${plural(added, "word")} added${skipped ? `, ${there}` : ""}.`;
  if (skipped) return `Nothing new: ${there}.`;
  return "No words found in that file. It works with a CSV file or with one word per line.";
}

export function ImportResult({ report, onClose }: { report: ImportReport | null; onClose: () => void }) {
  return (
    <div role="status">
      {report && (
        <div className={styles.result}>
          <span>{result(report)}</span>
          <IconButton icon={X} label="Dismiss" onClick={onClose} />
        </div>
      )}
    </div>
  );
}
