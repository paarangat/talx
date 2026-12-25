import { useState } from "react";
import type { StylePreview } from "../../../lib/bindings";
import { call } from "../../../lib/ipc";
import { useStyles } from "../../../lib/queries";
import { Button, MarkedText, Section, TextArea, toastProblem } from "../../../ui";
import styles from "../settings.module.css";
import { Anchor } from "./Setting";

const SAID =
  "um hi priya so i looked at the the numbers and we're like twelve percent over can you ask daniel no sorry ilya to send the june invoice";

/** The same words you might say, tidied the way it is set up now. */
export function TryWriting({ model }: { model: boolean }) {
  const { data: all = [] } = useStyles();
  const [sample, setSample] = useState(SAID);
  const [result, setResult] = useState<StylePreview | null>(null);
  const [busy, setBusy] = useState(false);
  const style = all.find(({ builtIn }) => builtIn) ?? all[0];
  const run = async () => {
    if (!style) return;
    setBusy(true);
    try {
      const strength = model ? "medium" : "light";
      setResult(await call("preview_style", { style: { ...style, strength }, sample }));
    } catch (error) {
      toastProblem(error);
    }
    setBusy(false);
  };
  return (
    <Section level={3} title="Try it">
      <Anchor id="try">
        <div className={styles.try}>
          <TextArea label="What you say" value={sample} onChange={setSample} />
          <Button busy={busy} disabled={!sample.trim()} onClick={run}>
            Tidy it up
          </Button>
          <div role="status">
            {result && (
              <p className={`${styles.result} selectable`} dir="auto">
                <MarkedText marks={result.marks} show />
              </p>
            )}
          </div>
        </div>
      </Anchor>
    </Section>
  );
}
