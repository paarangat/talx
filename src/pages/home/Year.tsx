import { type KeyboardEvent, type PointerEvent, useCallback, useMemo, useState } from "react";
import { isoDate, plural } from "../../lib/format";
import { useDays, useStats } from "../../lib/queries";
import { Canvas, Page } from "../../ui";
import { dayAt, drawYear, type YearDay } from "./drawYear";
import { streakLine } from "./streak";
import { useToday } from "./useToday";
import styles from "./Year.module.css";

const dateOf = new Intl.DateTimeFormat(navigator.language, { day: "numeric", month: "long" });
const monthOf = new Intl.DateTimeFormat(navigator.language, { month: "long" });

/** Every day from 1 January to today, also the quiet ones. */
function useYear() {
  const today = useToday();
  const year = new Date(today).getFullYear();
  const { data } = useDays(`${year}-01-01`, isoDate(today));
  const days = useMemo(() => {
    const words = new Map(data?.map((one) => [one.date, one.words]));
    const all: YearDay[] = [];
    for (const at = new Date(year, 0, 1); at.getTime() <= today; at.setDate(at.getDate() + 1))
      all.push({ month: at.getMonth(), day: at.getDate(), words: words.get(isoDate(at.getTime())) ?? 0 });
    return all;
  }, [data, year, today]);
  return { year, days, loaded: data !== undefined };
}

export function Year() {
  const { year, days, loaded } = useYear();
  const { data: stats } = useStats();
  const [at, setAt] = useState<number | null>(null);
  const hot = at === null ? null : (days[at] ?? null);
  const draw = useCallback(
    (canvas: HTMLCanvasElement) => drawYear(canvas, year, loaded ? days : [], hot),
    [year, days, loaded, hot],
  );

  const say = ({ month, day, words }: YearDay) =>
    `${dateOf.format(new Date(year, month, day))}: ${words ? plural(words, "word") : "a quiet day"}`;
  const point = (event: PointerEvent<HTMLElement>) => {
    const { left, top } = event.currentTarget.getBoundingClientRect();
    const under = dayAt(event.currentTarget, event.clientX - left, event.clientY - top);
    const found = days.findIndex((one) => one.month === under.month && one.day === under.day);
    setAt(found < 0 ? null : found);
  };
  const keys = (event: KeyboardEvent) => {
    const last = days.length - 1;
    const now = at ?? last;
    const to = {
      ArrowRight: now + 1,
      ArrowLeft: now - 1,
      ArrowDown: now + 30,
      ArrowUp: now - 30,
      Home: 0,
      End: last,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    setAt(Math.max(0, Math.min(last, to)));
  };
  const months = Array.from({ length: (days.at(-1)?.month ?? 0) + 1 }, (_, month) => {
    const spoken = days.filter((one) => one.month === month && one.words);
    return { month, spoken: spoken.length, words: spoken.reduce((sum, one) => sum + one.words, 0) };
  });

  return (
    <Page
      title="Your year"
      back={{ label: "Today", to: "home" }}
      lead={hot ? say(hot) : stats && streakLine(stats)}
    >
      <div
        role="slider"
        tabIndex={0}
        aria-label="Day"
        aria-valuemin={1}
        aria-valuemax={days.length}
        aria-valuenow={(at ?? days.length - 1) + 1}
        aria-valuetext={say(hot ?? days.at(-1) ?? { month: 0, day: 1, words: 0 })}
        className={styles.year}
        onPointerMove={point}
        onPointerLeave={() => setAt(null)}
        onFocus={(event) => event.currentTarget.matches(":focus-visible") && setAt(days.length - 1)}
        onBlur={() => setAt(null)}
        onKeyDown={keys}
      >
        <Canvas draw={draw} height="100%" />
      </div>
      {stats?.milestone && (
        <p className={styles.all}>
          {plural(stats.totalWords, "word")} in all, {stats.milestone}.
        </p>
      )}
      <table className="sr">
        <caption>Words by month</caption>
        <tbody>
          {months.map(({ month, spoken, words }) => (
            <tr key={month}>
              <th scope="row">{monthOf.format(new Date(year, month, 1))}</th>
              <td>{plural(words, "word")}</td>
              <td>{plural(spoken, "day")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Page>
  );
}
