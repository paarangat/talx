import type { Problem, SessionMode, SessionPhase, SessionState } from "../lib/bindings";
import type { Events } from "../lib/ipc";
import { speech } from "./voice";

type Emit = <E extends keyof Events>(event: E, payload: Events[E]) => void;

const SAID =
  "Finishing the contract this morning, then lunch with Ilya at one. After that I want to go through the three open questions about notes, and call Marta before the shop closes.".split(
    " ",
  );

export const IDLE: SessionState = {
  phase: "idle",
  mode: "hold",
  startedAt: null,
  live: null,
  dictationId: null,
  words: null,
  appName: null,
  noteId: null,
  problem: null,
  undoUntil: null,
};

interface Host {
  emit: Emit;
  /** Keeps what was said and returns the id of the dictation, or null when nothing is saved. */
  save(said: {
    text: string;
    words: number;
    levels: number[];
    mode: SessionMode;
    noteId: string | null;
  }): string | null;
  /** Puts the note the recording belongs to in place. */
  noteFor(noteId: string | null): string;
  liveWords(): boolean;
}

/** A recording without a microphone: made-up levels, words that settle, and the wait afterwards. */
export function fakeSession(host: Host) {
  const voice = speech(60, 41);
  let state = IDLE;
  let levels: number[] = [];
  let ticking: ReturnType<typeof setInterval> | undefined;
  let later: ReturnType<typeof setTimeout> | undefined;

  const set = (patch: Partial<SessionState>) => {
    state = { ...state, ...patch };
    host.emit("session", state);
  };
  const rest = () => {
    clearInterval(ticking);
    clearTimeout(later);
    ticking = undefined;
  };
  const wordsSoFar = () => Math.min(SAID.length, Math.floor((levels.length / 20) * 2.4));

  function listen() {
    clearInterval(ticking);
    ticking = setInterval(() => {
      const level = voice[levels.length % voice.length] ?? 0;
      levels.push(level);
      host.emit("level", level);
      if (levels.length % 8 || !host.liveWords()) return;
      const heard = wordsSoFar();
      const settled = Math.max(0, heard - 2);
      set({
        live: { settled: SAID.slice(0, settled).join(" "), moving: SAID.slice(settled, heard).join(" ") },
      });
    }, 50);
  }

  function write() {
    rest();
    set({ phase: "hearing", live: null });
    later = setTimeout(() => {
      set({ phase: "tidying" });
      later = setTimeout(() => {
        const words = Math.max(3, wordsSoFar());
        const text = SAID.slice(0, words)
          .join(" ")
          .replace(/[,.]?$/, ".");
        const id = host.save({ text, words, levels, mode: state.mode, noteId: state.noteId });
        set({
          phase: "written",
          dictationId: id,
          words,
          appName: state.mode === "note" ? null : "Mail",
          live: null,
        });
        later = setTimeout(() => set(IDLE), 1800);
      }, 600);
    }, 500);
  }

  return {
    state: () => state,
    start(mode: SessionMode, noteId: string | null) {
      if (state.phase === "listening" || state.phase === "starting") return;
      rest();
      levels = [];
      set({ ...IDLE, phase: "starting", mode, noteId: mode === "note" ? host.noteFor(noteId) : null });
      later = setTimeout(() => {
        set({
          phase: "listening",
          startedAt: Date.now(),
          live: host.liveWords() ? { settled: "", moving: "" } : null,
        });
        listen();
      }, 120);
    },
    stop() {
      if (state.phase === "listening" || state.phase === "paused" || state.phase === "starting") write();
    },
    cancel() {
      if (!ticking && state.phase !== "paused" && state.phase !== "starting") return;
      rest();
      set({ phase: "cancelled", undoUntil: Date.now() + 8000, live: null });
      later = setTimeout(() => set(IDLE), 8000);
    },
    undoCancel() {
      if (state.phase === "cancelled") write();
    },
    pause(paused: boolean) {
      if (paused && state.phase === "listening") {
        clearInterval(ticking);
        set({ phase: "paused" });
      } else if (!paused && state.phase === "paused") {
        set({ phase: "listening" });
        listen();
      }
    },
    dismiss() {
      rest();
      set(IDLE);
    },
    /** Loudness on its own, for the microphone test. */
    test(on: boolean) {
      rest();
      let i = 0;
      if (on) ticking = setInterval(() => host.emit("level", voice[i++ % voice.length] ?? 0), 50);
    },
    /** Holds one state still, for `pill.html?state=listening`. */
    pose(phase: SessionPhase, mode: SessionMode, problem: Problem | null) {
      const talking = phase === "listening" || phase === "paused";
      state = {
        ...IDLE,
        phase,
        mode,
        problem: phase === "failed" ? problem : null,
        startedAt: talking ? Date.now() - 9000 : null,
        live:
          talking && host.liveWords() ? { settled: SAID.slice(0, 11).join(" "), moving: "After that" } : null,
        words: phase === "written" || phase === "copied" ? 49 : null,
        appName: phase === "written" ? "Mail" : null,
        undoUntil: phase === "cancelled" ? Date.now() + 8000 : null,
      };
      levels = voice.slice(0, 180);
      host.emit("session", { ...state, phase: "starting" });
      for (const level of levels) host.emit("level", level);
      host.emit("session", state);
      if (phase === "listening") {
        let i = levels.length;
        ticking = setInterval(() => host.emit("level", voice[i++ % voice.length] ?? 0), 50);
      }
    },
  };
}
