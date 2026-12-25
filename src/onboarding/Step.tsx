import { type ReactNode, useEffect, useRef } from "react";
import { platform } from "../lib/platform";
import { Button } from "../ui";
import styles from "./Onboarding.module.css";
import type { Way } from "./steps";

interface StepProps {
  way: Way;
  title: string;
  lead: ReactNode;
  children: ReactNode;
  /** The one thing to do now. It keeps its place through all steps. */
  action: { label: string; run: () => void; busy?: boolean };
  /** What it costs to go on without it. Leave out when nothing is missing. */
  skip?: string;
}

/** The frame every step shares, so that each button is where it was a moment ago. */
export function Step({ way, title, lead, children, action, skip }: StepProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  return (
    <main className={styles.page}>
      <div className={styles.strip} data-tauri-drag-region={platform === "macos" || undefined} />
      <div className={styles.column}>
        <p className="quiet">{way.place}</p>
        <h1 ref={heading} tabIndex={-1}>
          {title}
        </h1>
        <p className={styles.lead}>{lead}</p>
        <div className={styles.stage}>{children}</div>
        <div className={styles.actions}>
          <Button kind="primary" busy={action.busy} onClick={action.run}>
            {action.label}
          </Button>
          {way.back && <Button onClick={way.back}>Back</Button>}
          {skip && (
            <Button kind="quiet" onClick={way.next}>
              Skip
            </Button>
          )}
        </div>
        {skip && <p className={styles.cost}>If you skip this: {skip}</p>}
      </div>
    </main>
  );
}
