import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { call, type Style } from "../../lib/ipc";
import { asProblem } from "../../lib/problems";
import { MarkedText, TextArea } from "../../ui";
import styles from "./Styles.module.css";

const EXAMPLE =
  "um hi priya so i looked at the the numbers and we're like twelve percent over can you ask daniel no sorry ilya to send the june invoice";

/** Stays while you look at other styles, so that they can be compared. Forgotten with the window. */
let lastSample = EXAMPLE;

/** The same text a moment later: a writing model should not be asked at every key. */
function useSettled(text: string) {
  const [settled, setSettled] = useState(text);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(text), 600);
    return () => clearTimeout(timer);
  }, [text]);
  return settled;
}

/** One sentence, before and after, with the settings above and below it. */
export function StyleSample({ style, model }: { style: Style; model: string }) {
  const [sample, setSample] = useState(lastSample);
  const [editing, setEditing] = useState(false);
  const opener = useRef<HTMLButtonElement>(null);
  const said = useSettled(sample).trim();
  lastSample = sample;

  const { strength, instructions, dropFinalStop, lowerCase } = style;
  const { data, error, isPlaceholderData } = useQuery({
    queryKey: ["stylePreview", { strength, instructions, dropFinalStop, lowerCase, model }, said],
    queryFn: () => call("preview_style", { style, sample: said }),
    placeholderData: (previous) => previous,
    enabled: Boolean(said),
  });
  const close = () => {
    flushSync(() => {
      setEditing(false);
      if (!sample.trim()) setSample(EXAMPLE);
    });
    opener.current?.focus();
  };

  return (
    <section className={styles.sample} aria-label="Example">
      <div className={styles.sampleHead}>
        <span className="quiet">
          {sample === EXAMPLE ? "The same sentence, every time" : "Your sentence"}
        </span>
        {editing ? (
          <button type="button" className="link" onClick={close}>
            Done
          </button>
        ) : (
          <button ref={opener} type="button" className="link" onClick={() => setEditing(true)}>
            Use my own
          </button>
        )}
        {sample !== EXAMPLE && !editing && (
          <button type="button" className="link" onClick={() => setSample(EXAMPLE)}>
            Back to the example
          </button>
        )}
      </div>
      {editing && (
        <TextArea
          label="Write it the way you would say it"
          hideLabel
          autoFocus
          onFocus={(event) => event.currentTarget.select()}
          rows={3}
          value={sample}
          onChange={setSample}
          onKeyDown={(event) => {
            if (event.key !== "Escape" && (event.key !== "Enter" || event.shiftKey)) return;
            event.preventDefault();
            event.stopPropagation();
            close();
          }}
        />
      )}
      {error ? (
        <p role="alert">{asProblem(error).message}</p>
      ) : (
        data && (
          <p className={styles.result} dir="auto" data-old={isPlaceholderData || undefined}>
            <MarkedText marks={data.marks} show />
          </p>
        )
      )}
    </section>
  );
}
