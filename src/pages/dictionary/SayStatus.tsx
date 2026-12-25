import { problemAction } from "../../lib/problems";
import { LivePrint } from "../../ui";
import styles from "./Dictionary.module.css";
import { type Saying, TIMES } from "./useSayIt";

const quoted = (heard: string[]) => heard.map((one) => `“${one}”`).join(" and ");

function sentence(saying: Saying, word: string) {
  switch (saying.step) {
    case "idle":
      return "“Sounds like” is what Talx writes by mistake. Say the word three times and it fills in by itself.";
    case "listening":
      return `Say “${word}”. ${saying.time} of ${TIMES}`;
    case "writing":
      return `Listening back. ${saying.time} of ${TIMES}`;
    case "done":
      return saying.heard.length
        ? `Talx heard ${quoted(saying.heard)}. From now on that becomes “${word}”.`
        : `Talx heard “${word}” every time. You may not need it here.`;
    case "failed":
      return saying.problem.message;
  }
}

/** The quiet line under the fields: what "Sounds like" is for, then how "Say it" is going. */
export function SayStatus({ saying, word }: { saying: Saying; word: string }) {
  const fix = saying.step === "failed" ? problemAction(saying.problem) : null;
  return (
    <div className={styles.say} data-step={saying.step}>
      <p role={saying.step === "failed" ? "alert" : "status"}>
        {sentence(saying, word)}
        {fix && (
          <>
            {" "}
            <button type="button" className="link" onClick={fix.run}>
              {fix.label}
            </button>
          </>
        )}
      </p>
      {saying.step === "listening" && <LivePrint height={22} />}
    </div>
  );
}
