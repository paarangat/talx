import { type KeyboardEvent, useCallback, useEffect, useReducer, useRef, useState } from "react";
import type { Dictation } from "../../lib/bindings";
import { clock, plural, shortTime, time } from "../../lib/format";
import { link } from "../../lib/router";
import { voiceLevels } from "../../lib/voice";
import { Canvas, cx, useLessMotion } from "../../ui";
import styles from "./Band.module.css";
import { drawBand, place } from "./drawBand";

const HEIGHT = 168;
const ROOM = 18;
/** How long the live colour takes to set to copper. */
const SETS = 1100;
/** Sound arrives 20 times a second, so more pictures than this only cost battery. */
const FRAME = 1000 / 31;

interface BandProps {
  /** Oldest first. */
  day: Dictation[];
  /** Somebody is talking, or Talx is writing it down. */
  live: boolean;
  /** Just written, and part of `day` already. */
  fresh: string | null;
}

function useWidth() {
  const ref = useRef<HTMLElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const watch = new ResizeObserver(() => setWidth(element.clientWidth));
    watch.observe(element);
    return () => watch.disconnect();
  }, []);
  return [ref, width] as const;
}

const heard = () => {
  const levels = voiceLevels();
  return { id: "live", levels, seconds: Math.max(0.3, levels.length / 20) };
};

/** Today in one line: a print for everything you said, in order. */
export function Band({ day, live, fresh }: BandProps) {
  const [box, width] = useWidth();
  const [hot, setHot] = useState<string | null>(null);
  const [stop, setStop] = useState<string | null>(null); // where Tab enters
  const [, beat] = useReducer((n: number) => n + 1, 0);
  const lessMotion = useLessMotion();
  const arrival = useRef({ id: "", at: 0 });

  const draw = useCallback(
    (canvas: HTMLCanvasElement) => {
      const said = day.map(({ id, levels, durationMs }) => ({ id, levels, seconds: durationMs / 1000 }));
      if (live)
        return drawBand(canvas, [...said, heard()], { hot: null, setting: 0, room: day.length ? ROOM : 0 });
      if (!fresh || said.at(-1)?.id !== fresh) return drawBand(canvas, said, { hot, setting: null, room: 0 });
      if (arrival.current.id !== fresh) arrival.current = { id: fresh, at: performance.now() };
      const done = lessMotion ? 1 : Math.min(1, (performance.now() - arrival.current.at) / SETS);
      drawBand(canvas, said, { hot, setting: done, room: day.length > 1 ? ROOM * (1 - done) : 0 });
    },
    [day, live, fresh, hot, lessMotion],
  );

  useEffect(() => {
    const canvas = box.current?.querySelector("canvas");
    if (!(live || fresh) || !canvas) return;
    let drawn = 0;
    let frame = requestAnimationFrame(function tick(now) {
      frame = requestAnimationFrame(tick);
      if (now - drawn < FRAME) return;
      drawn = now;
      draw(canvas);
      // The print has set: nothing moves until somebody talks again.
      if (!live && now - arrival.current.at > SETS) cancelAnimationFrame(frame);
    });
    return () => cancelAnimationFrame(frame);
  }, [draw, live, fresh, box]);
  // The buttons and times only have to keep up with the seconds.
  useEffect(() => {
    if (!live) return;
    const timer = setInterval(beat, 250);
    return () => clearInterval(timer);
  }, [live]);

  const seconds = day.map((one) => one.durationMs / 1000);
  const now = live ? heard().seconds : 0;
  const spots = place(live ? [...seconds, now] : seconds, width, live && day.length ? ROOM : 0);
  const middle = (i: number) => {
    const spot = spots[i];
    return spot ? Math.max(16, Math.min(width - 16, spot.x + spot.width / 2)) : 0;
  };
  const hotAt = live ? -1 : day.findIndex((one) => one.id === hot);
  const pointed = day[hotAt];
  const entry = day.some((one) => one.id === stop) ? stop : day.at(-1)?.id;

  const apart = day.length > 24 ? 84 : 42;
  let last = Number.NEGATIVE_INFINITY;
  const timeAt = day.map((_, i) => {
    const at = middle(i);
    const fits = at - last >= apart && !(live && middle(day.length) - at < 44);
    if (fits) last = at;
    return pointed ? i === hotAt || (fits && Math.abs(at - middle(hotAt)) >= 40) : fits;
  });

  const keys = (event: KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    const links = box.current?.querySelectorAll("a");
    if (!step || !links) return;
    event.preventDefault();
    links[[...links].indexOf(event.target as HTMLAnchorElement) + step]?.focus();
  };

  return (
    <section
      ref={box}
      className={styles.band}
      aria-label="Today, in order"
      onKeyDown={keys}
      onPointerLeave={() => setHot(null)}
      onBlur={() => setHot(null)}
    >
      <Canvas draw={draw} height={HEIGHT} className={styles.canvas} />
      {day.map(({ id, createdAt, app, words, text }, i) => {
        const { x, width: w } = spots[i] ?? { x: 0, width: 0 };
        const start = text.split(" ").slice(0, 9).join(" ");
        const name = [time(createdAt), app?.name, plural(words, "word")].filter(Boolean).join(", ");
        const to = link(`home/${id}`);
        return (
          <a
            key={id}
            href={to.href}
            onClick={to.onClick}
            tabIndex={id === entry ? 0 : -1}
            style={{ left: x, width: (spots[i + 1]?.x ?? x + w) - x }}
            onPointerEnter={() => setHot(id)}
            onFocus={(event) => {
              setStop(id);
              if (event.currentTarget.matches(":focus-visible")) setHot(id);
            }}
          >
            <span className="sr">{`${name}. ${start}`}</span>
          </a>
        );
      })}
      {day.map(
        ({ id, createdAt }, i) =>
          timeAt[i] && (
            <time key={id} aria-hidden className={cx(i === hotAt && styles.hot)} style={{ left: middle(i) }}>
              {shortTime(createdAt)}
            </time>
          ),
      )}
      {live && (
        <time aria-hidden className={styles.live} style={{ left: middle(day.length) }}>
          {clock(now)}
        </time>
      )}
      {pointed && (
        // Slides from its left edge to its right edge along the band, so it never leaves the page.
        <div
          className={styles.tip}
          aria-hidden
          style={{ left: middle(hotAt), translate: `-${(middle(hotAt) / width) * 100}% 0` }}
        >
          <b>{[time(pointed.createdAt), pointed.app?.name].filter(Boolean).join(", ")}</b>
          <span dir="auto">
            {pointed.text.split(" ").slice(0, 9).join(" ") || pointed.problem?.message}
            {pointed.words > 9 && "…"}
          </span>
        </div>
      )}
    </section>
  );
}
