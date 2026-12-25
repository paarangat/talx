import { useRef } from "react";
import type { SessionState } from "../lib/bindings";
import { useSession, useSettings } from "../lib/queries";
import { Announcer } from "./Announcer";
import { Cancelled } from "./Cancelled";
import { Idle } from "./Idle";
import { Listening } from "./Listening";
import { Message } from "./Message";
import styles from "./Pill.module.css";
import { usePillSize } from "./usePillSize";
import { Writing } from "./Writing";

function Face({ session }: { session: SessionState }) {
  switch (session.phase) {
    case "idle":
      return <Idle />;
    case "starting":
    case "listening":
    case "paused":
      return <Listening session={session} />;
    case "hearing":
    case "tidying":
      return <Writing phase={session.phase} />;
    case "cancelled":
      return <Cancelled undoUntil={session.undoUntil} />;
    default:
      // A new message starts its own time on screen.
      return <Message key={session.phase} session={session} />;
  }
}

/** The small window that floats over every app: what Talx is doing, and the one button for it. */
export function Pill() {
  const session = useSession();
  const { anchor } = useSettings().settings.pill;
  const content = useRef<HTMLDivElement>(null);
  const size = usePillSize(content);
  return (
    <main className={styles.window} data-anchor={anchor}>
      <div
        className={styles.pill}
        style={size ?? undefined}
        data-idle={session.phase === "idle" || undefined}
      >
        <div className={styles.content} ref={content}>
          <Face session={session} />
        </div>
      </div>
      <Announcer session={session} />
    </main>
  );
}
