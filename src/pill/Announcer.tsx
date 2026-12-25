import type { SessionState } from "../lib/bindings";
import { platform } from "../lib/platform";
import { spokenShortcut } from "../lib/shortcut";
import { PASTE, written } from "./Message";

/** What a screen reader says. Never the words themselves: they would talk over the speaker. */
export function announcement(session: SessionState): string {
  const why = session.problem ? ` ${session.problem.message}` : "";
  switch (session.phase) {
    case "listening":
      return `Listening.${why}`;
    case "paused":
      return "Paused.";
    case "hearing":
    case "tidying":
      return "Stopped. Writing.";
    case "written":
      return `${session.words && session.mode !== "edit" ? `Written: ${session.words} words.` : `${written(session)}.`}${why}`;
    case "copied":
      return `Copied. Press ${spokenShortcut(PASTE, platform)} to paste.${why}`;
    case "nothingHeard":
      return `No speech heard.${why}`;
    case "cancelled":
      return "Cancelled. You can undo this for 8 seconds.";
    default:
      return "";
  }
}

/** Both stay in the page, because a region that appears together with its text is often not read. */
export const Announcer = ({ session }: { session: SessionState }) => (
  <>
    <p className="sr" role="status">
      {announcement(session)}
    </p>
    <p className="sr" role="alert">
      {session.phase === "failed" && session.problem?.message}
    </p>
  </>
);
