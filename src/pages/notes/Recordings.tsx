import { ChevronDown } from "lucide-react";
import { useId, useState } from "react";
import type { NoteRecording } from "../../lib/bindings";
import { dayAndTime } from "../../lib/format";
import { CopyButton, cx, Icon, Player } from "../../ui";
import styles from "./Recordings.module.css";

function Recording({ recording }: { recording: NoteRecording }) {
  const { id, levels, durationMs, hasAudio, createdAt, transcript } = recording;
  const [open, setOpen] = useState(false);
  const words = useId();
  return (
    <li className={styles.one}>
      <Player id={id} levels={levels} durationMs={durationMs} hasAudio={hasAudio} height={36} />
      <div className={cx(styles.about, hasAudio && styles.beside)}>
        <span>{dayAndTime(createdAt)}</span>
        {transcript && (
          <button
            type="button"
            className={styles.more}
            aria-expanded={open}
            aria-controls={words}
            onClick={() => setOpen(!open)}
          >
            Exact words
            <Icon of={ChevronDown} />
          </button>
        )}
      </div>
      <div id={words} hidden={!open} className={cx(styles.words, hasAudio && styles.beside)}>
        <p className="selectable" dir="auto">
          {transcript}
        </p>
        <CopyButton text={transcript} />
      </div>
    </li>
  );
}

/** What was said for this note: the sound, and the words before anybody edited them. */
export function Recordings({ recordings }: { recordings: NoteRecording[] }) {
  if (!recordings.length) return null;
  return (
    <section className={styles.all}>
      <h2>{recordings.length === 1 ? "Recording" : "Recordings"}</h2>
      <ul>
        {recordings.map((recording) => (
          <Recording key={recording.id} recording={recording} />
        ))}
      </ul>
    </section>
  );
}
