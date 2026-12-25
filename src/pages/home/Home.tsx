import { Mic, Square } from "lucide-react";
import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef } from "react";
import type { Dictation, SessionState, Stats } from "../../lib/bindings";
import { day, isoDate, plural } from "../../lib/format";
import { call } from "../../lib/ipc";
import {
  isListening,
  isWriting,
  useDictationsSince,
  useOlderDictations,
  useSession,
  useSettings,
  useStats,
} from "../../lib/queries";
import { currentPath, link } from "../../lib/router";
import { Button, Empty, Keys, Page, toastProblem } from "../../ui";
import { Band } from "./Band";
import styles from "./Home.module.css";
import { rowId, SaidRow } from "./SaidRow";
import { Setup } from "./Setup";
import { useToday } from "./useToday";

/** Speech that becomes part of the day, unlike a note or a practice run. */
const forToday = ({ mode }: SessionState) =>
  mode === "hold" || mode === "handsFree" || mode === "keepListening";

/** The entry of the recording that is running now already exists, but it is not a leftover. */
const isLeftover = ({ status, createdAt }: Dictation, session: SessionState) =>
  status !== "pending" ||
  !(isListening(session) || isWriting(session)) ||
  createdAt < (session.startedAt ?? Date.now()) - 2000;

function byDay(all: Dictation[]) {
  const days = new Map<string, Dictation[]>();
  for (const one of all) {
    const date = isoDate(one.createdAt);
    const same = days.get(date);
    if (same) same.push(one);
    else days.set(date, [one]);
  }
  return [...days.values()];
}

function Lead({ stats: { today, minutesSavedToday: saved, streak } }: { stats: Stats }) {
  const words = today.words ? plural(today.words, "word") : "Nothing yet today";
  return (
    <>
      <span>
        {saved >= 1 ? `${words}, about ${plural(Math.round(saved), "minute")} saved.` : `${words}.`}
      </span>
      <a className="link" {...link("home/year")}>
        {streak > 1 ? `${streak} days in a row` : "Your year"}
      </a>
    </>
  );
}

function TalkButton({ session }: { session: SessionState }) {
  if (isListening(session))
    return (
      <Button kind="dye" icon={Square} onClick={() => call("stop_dictation").catch(toastProblem)}>
        Stop
      </Button>
    );
  return (
    <Button
      kind="primary"
      icon={Mic}
      busy={isWriting(session)}
      onClick={() => call("start_dictation", { mode: "handsFree", noteId: null }).catch(toastProblem)}
    >
      Start talking
    </Button>
  );
}

/** Gets the next page by itself when it comes near; the button is there for everybody else. */
function More({ busy, onMore }: { busy: boolean; onMore: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!ref.current || busy || !("IntersectionObserver" in window)) return;
    const near = new IntersectionObserver(([entry]) => entry?.isIntersecting && onMore(), {
      rootMargin: "600px",
    });
    near.observe(ref.current);
    return () => near.disconnect();
  }, [busy, onMore]);
  return (
    <div ref={ref} className={styles.more}>
      <Button busy={busy} onClick={onMore}>
        Show older
      </Button>
    </div>
  );
}

/** Coming back from a dictation finds the list where it was left. */
const left = { scroll: 0, opened: "" };
function useKeepPlace(ready: boolean) {
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!ready || !left.opened) return;
    const scroller = list.current?.closest("[data-scroll]");
    if (scroller) scroller.scrollTop = left.scroll;
    document.getElementById(rowId(left.opened))?.focus({ preventScroll: true });
    left.opened = "";
  }, [ready]);
  useEffect(() => {
    const scroller = list.current?.closest("[data-scroll]");
    const remember = () => {
      const [, opened = ""] = currentPath().split("/");
      left.opened = opened;
      left.scroll = scroller?.scrollTop ?? 0;
    };
    addEventListener("hashchange", remember);
    return () => removeEventListener("hashchange", remember);
  }, []);
  return list;
}

export function Home() {
  const { shortcuts, general } = useSettings().settings;
  const session = useSession();
  const { data: stats } = useStats();
  const midnight = useToday();
  const { data: todays } = useDictationsSince(midnight);
  const older = useOlderDictations(midnight);
  const today = useMemo(() => todays?.filter((one) => isLeftover(one, session)) ?? [], [todays, session]);
  const past = useMemo(() => byDay(older.data?.pages.flat() ?? []), [older.data]);
  const oldestFirst = useMemo(() => [...today].reverse(), [today]);
  const loaded = todays !== undefined && !older.isPending;
  const place = useKeepPlace(loaded);

  const arrived = today.some((one) => one.id === session.dictationId);
  const speaking = isListening(session) || isWriting(session);
  const live = forToday(session) && (speaking || (session.dictationId !== null && !arrived));
  const fresh = arrived ? session.dictationId : null;
  const nothing = loaded && !today.length && !past.length;

  const rows = (all: Dictation[]): ReactNode => (
    <ol>
      {all.map((one) => (
        <SaidRow key={one.id} said={one} fresh={one.id === fresh} />
      ))}
    </ol>
  );
  return (
    <Page
      title="Today"
      action={<TalkButton session={session} />}
      lead={stats && general.showStats && !nothing && <Lead stats={stats} />}
    >
      <div ref={place}>
        <Setup />
        <Band day={oldestFirst} live={live} fresh={fresh} />
        {nothing && !live && (
          <Empty
            title={
              shortcuts.dictate ? (
                <>
                  Hold <Keys keys={shortcuts.dictate} /> anywhere and talk.
                </>
              ) : (
                "Press Start talking and speak."
              )
            }
          >
            <p>
              Let go, and the text appears where your cursor is. Everything you say today is kept here, so you
              can copy it again.
            </p>
          </Empty>
        )}
        {rows(today)}
        {past.map((all) => (
          <section key={isoDate(all[0]?.createdAt ?? 0)}>
            <h2 className={styles.day}>{day(all[0]?.createdAt ?? 0)}</h2>
            {rows(all)}
          </section>
        ))}
        {older.hasNextPage && <More busy={older.isFetchingNextPage} onMore={older.fetchNextPage} />}
      </div>
      <span role="status" className="sr">
        {live && (isWriting(session) ? "Writing" : "Listening")}
        {fresh && "Written"}
      </span>
    </Page>
  );
}
