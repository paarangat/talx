// The app without the app. Answers every command of `lib/ipc.ts` from memory, so the interface
// runs in a plain browser. Reloading starts over.
//
// Pick a situation in the address: ?theme=dark  ?platform=windows  ?empty  ?onboarding  ?day=2
// ?failed (a dictation waiting to be tried again)  ?writing (a writing model is set up)
// /pill.html?state=listening&mode=handsFree&problem=pasteBlocked

import type {
  DayTotal,
  DictationDetail,
  LocalModel,
  Note,
  NoteSummary,
  Permissions,
  Problem,
  ProblemKind,
  SessionMode,
  SessionPhase,
  Settings,
  SystemPane,
} from "../lib/bindings";
import { isoDate } from "../lib/format";
import type { Backend, CommandName, Commands, Events } from "../lib/ipc";
import { platform, pretend } from "../lib/platform";
import * as sample from "./data";
import { fromText, putBack } from "./marks";
import { fakeSession } from "./session";
import { hum, speech } from "./voice";

const empty = pretend.has("empty") || pretend.has("onboarding");
/** Answers take a moment, as they do in the app. Tests do not wait. */
const DELAY = import.meta.env.MODE === "test" ? 0 : 25;

// ---- events

const handlers = new Map<string, Set<(payload: never) => void>>();
function emit<E extends keyof Events>(event: E, payload: Events[E]) {
  for (const handler of handlers.get(event) ?? []) handler(structuredClone(payload) as never);
}

const PROBLEMS: Partial<Record<ProblemKind, string>> = {
  microphoneDenied: "The microphone is switched off for Talx.",
  microphoneMissing: "No microphone found. Plug one in or choose another.",
  modelMissing: "Talx needs a voice model before it can write.",
  keyRejected: "Groq did not accept this key.",
  offline: "No internet connection. Your recording is safe.",
  timedOut: "Groq did not answer. Your recording is safe.",
  pasteBlocked: "Talx may not paste yet. Your text is on the clipboard.",
  secureField: "Talx does not write into password fields. Your text is on the clipboard.",
  writingModelMissing: "This needs a writing model. Set one up in Settings.",
  nothingSelected: "Select some text first, then say what to do with it.",
};
const problem = (
  kind: ProblemKind,
  message = PROBLEMS[kind] ?? "Something went wrong. Try again.",
): Problem => ({
  kind,
  message,
  action: null,
});

// ---- what the app would have in its database

const onlyFor = <T>(list: T[]) => (empty ? [] : list);
let settings: Settings = sample.settings(platform);
const theme = pretend.get("theme");
if (theme === "dark" || theme === "light") settings.appearance.theme = theme;
if (pretend.has("onboarding")) settings.onboardingDone = false;
if (pretend.has("writing"))
  settings.writing = { ...settings.writing, provider: "ollama", model: "gemma3:4b" };

let history = sample.history(empty ? 0 : Number(pretend.get("day") ?? 14));
let deleted: typeof history = [];
let notes = onlyFor(sample.notes());
let deletedNotes: Note[] = [];
let words = onlyFor(sample.words());
let snippets = onlyFor(sample.snippets());
let styles = sample.styles();
let models = sample.models();
let providers = sample.providers();
let permissions: Permissions = pretend.has("onboarding")
  ? { microphone: "notAsked", typing: "none", keyListening: false }
  : { microphone: "granted", typing: "full", keyListening: true };
const past = onlyFor(sample.pastDays());
let lastId = 5000;
const newId = (kind: string) => `${kind}${++lastId}`;

if (pretend.has("onboarding"))
  models = models.map((model) => ({ ...model, state: "absent", downloadedBytes: 0, secondsPerMinute: null }));
if (pretend.has("failed") && history[1])
  Object.assign(history[1].dictation, {
    status: "failed",
    text: "",
    raw: "",
    words: 0,
    problem: problem("timedOut"),
    delivery: "nowhere",
  });

const find = <T extends { id: string }>(list: T[], id: string): T => {
  const found = list.find((one) => one.id === id);
  if (!found) throw problem("unknown", "This is no longer here.");
  return found;
};
const entryOf = (id: string) => {
  const found = history.find((one) => one.dictation.id === id);
  if (!found) throw problem("unknown", "This dictation was deleted.");
  return found;
};
const detailOf = (id: string): DictationDetail => {
  const { dictation, tidied } = entryOf(id);
  return { dictation, marks: tidied.marks, changes: tidied.changes, guard: null };
};
function rewrite(id: string, tidy: ReturnType<typeof fromText>): DictationDetail {
  const entry = entryOf(id);
  entry.tidied = tidy;
  Object.assign(entry.dictation, { text: tidy.text, words: tidy.text.split(/\s+/).filter(Boolean).length });
  emit("changed", "history");
  return detailOf(id);
}
const summary = ({ id, title, markdown, createdAt, updatedAt, pinned, recordings }: Note): NoteSummary => ({
  id,
  title,
  preview: markdown.replace(/[#*[\]]/g, "").slice(0, 120),
  createdAt,
  updatedAt,
  pinned,
  levels: recordings[0]?.levels ?? [],
});
const blankNote = (): Note => {
  const now = Date.now();
  const note: Note = {
    id: newId("n"),
    title: "",
    doc: "",
    markdown: "",
    createdAt: now,
    updatedAt: now,
    pinned: false,
    recordings: [],
  };
  notes = [note, ...notes];
  emit("changed", "notes");
  return note;
};
function addToNote(id: string, text: string, levels: number[]) {
  const note = find(notes, id);
  const doc = note.doc ? JSON.parse(note.doc) : { type: "doc", content: [] };
  doc.content.push({ type: "paragraph", content: [{ type: "text", text }] });
  Object.assign(note, {
    doc: JSON.stringify(doc),
    markdown: [note.markdown, text].filter(Boolean).join("\n\n"),
    updatedAt: Date.now(),
    recordings: [
      ...note.recordings,
      {
        id: newId("r"),
        createdAt: Date.now(),
        durationMs: levels.length * 50,
        levels,
        hasAudio: true,
        transcript: text,
      },
    ],
  });
  emit("changed", "notes");
}
const today = (): DayTotal => {
  const date = isoDate(Date.now());
  const said = history.map((one) => one.dictation).filter((one) => isoDate(one.createdAt) === date);
  return {
    date,
    words: said.reduce((sum, one) => sum + one.words, 0),
    dictations: said.length,
    seconds: Math.round(said.reduce((sum, one) => sum + one.durationMs, 0) / 1000),
  };
};
const saved = (count: number) => Math.round(count / settings.general.typingWpm - count / 142);

const session = fakeSession({
  emit,
  liveWords: () => settings.speech.liveWords,
  noteFor: (id) => id ?? blankNote().id,
  save({ text, words: count, levels, mode, noteId }) {
    if (noteId) addToNote(noteId, text, levels);
    if (noteId || mode === "practice" || settings.privacy.privateMode) return null;
    const entry = sample.entry(Date.now(), count, null, fromText(text, "um"), ++lastId);
    Object.assign(entry.dictation, { levels, durationMs: levels.length * 50 });
    history = [entry, ...history];
    emit("changed", "history");
    return entry.dictation.id;
  },
});

// ---- downloads

const downloads = new Map<string, ReturnType<typeof setInterval>>();
function setModel(id: string, patch: Partial<LocalModel>) {
  models = models.map((model) => (model.id === id ? { ...model, ...patch } : model));
  emit("model", find(models, id));
}
function stopDownload(id: string) {
  clearInterval(downloads.get(id));
  downloads.delete(id);
}
function download(id: string) {
  stopDownload(id);
  const { sizeBytes } = find(models, id);
  setModel(id, { state: "downloading" });
  downloads.set(
    id,
    setInterval(() => {
      const downloadedBytes = Math.min(sizeBytes, find(models, id).downloadedBytes + sizeBytes / 60);
      setModel(id, { downloadedBytes });
      if (downloadedBytes < sizeBytes) return;
      stopDownload(id);
      setModel(id, { state: "checking" });
      setTimeout(() => setModel(id, { state: "ready" }), 700);
    }, 150),
  );
}

function allow(pane: SystemPane) {
  if (pane === "microphone") permissions = { ...permissions, microphone: "granted" };
  if (pane === "typing") permissions = { ...permissions, typing: "full" };
  if (pane === "keyListening") permissions = { ...permissions, keyListening: true };
  emit("permissions", permissions);
}

const NOTE_ACTIONS = {
  tidy: (note: Note) => note.markdown,
  summarise: () =>
    "The floor can start the week after the ninth. The kitchen has to be empty by the Friday before.",
  findTodos: () =>
    "- [ ] Clear the kitchen and the window shelves\n- [ ] Decide on the outdoor socket by Monday",
};

type Answers = { [K in CommandName]: (args: Commands[K][0]) => Commands[K][1] | Promise<Commands[K][1]> };

const answers: Answers = {
  get_settings: () => settings,
  save_settings: ({ settings: next }) => {
    settings = structuredClone(next);
    emit("settings", settings);
    return settings;
  },
  check_shortcut: ({ action, keys }) => {
    if (!keys) return { ok: true, reason: null };
    if (keys === "Cmd+Space") return { ok: false, reason: "macOS uses this for Spotlight." };
    const taken = Object.entries(settings.shortcuts).some(([name, used]) => name !== action && used === keys);
    return taken
      ? { ok: false, reason: "Talx already uses this for something else." }
      : { ok: true, reason: null };
  },
  pause_shortcuts: () => null,
  list_running_apps: () => sample.runningApps,

  session_state: () => session.state(),
  start_dictation: ({ mode, noteId }) => {
    session.start(mode, noteId);
    return null;
  },
  stop_dictation: () => {
    session.stop();
    return null;
  },
  cancel_dictation: () => {
    session.cancel();
    return null;
  },
  undo_cancel: () => {
    session.undoCancel();
    return null;
  },
  pause_dictation: ({ paused }) => {
    session.pause(paused);
    return null;
  },
  dismiss_session: () => {
    session.dismiss();
    return null;
  },

  list_dictations: ({ query: { text, before, since, limit } }) =>
    history
      .map((one) => one.dictation)
      .filter(
        (one) =>
          one.text.toLowerCase().includes(text.toLowerCase()) &&
          (before === null || one.createdAt < before) &&
          (since === null || one.createdAt >= since),
      )
      .sort((a, b) => b.createdAt - a.createdAt)
      .slice(0, limit),
  get_dictation: ({ id }) => detailOf(id),
  set_dictation_text: ({ id, text }) => rewrite(id, { ...fromText(text, "um"), text }),
  put_back: ({ id, changeId }) => rewrite(id, putBack(entryOf(id).tidied, changeId)),
  retry_dictation: async ({ id }) => {
    await new Promise((done) => setTimeout(done, DELAY * 40));
    const { dictation, tidied } = entryOf(id);
    Object.assign(dictation, { status: "done", problem: null });
    return rewrite(id, tidied.text ? tidied : fromText("This one worked the second time.", "um"));
  },
  restyle_dictation: ({ id, strength }) => {
    const entry = entryOf(id);
    entry.dictation.strength = strength;
    return rewrite(id, entry.tidied);
  },
  copy_text: ({ text }) => {
    navigator.clipboard?.writeText(text).catch(() => {});
    return null;
  },
  paste_dictation: () => null,
  delete_dictations: ({ ids }) => {
    deleted = [...deleted, ...history.filter((one) => ids.includes(one.dictation.id))];
    history = history.filter((one) => !ids.includes(one.dictation.id));
    emit("changed", "history");
    return null;
  },
  restore_dictations: ({ ids }) => {
    history = [...history, ...deleted.filter((one) => ids.includes(one.dictation.id))];
    deleted = deleted.filter((one) => !ids.includes(one.dictation.id));
    emit("changed", "history");
    return null;
  },
  clear_history: () => {
    history = [];
    emit("changed", "history");
    return null;
  },
  recording_path: ({ id }) => {
    const recording =
      history.find((one) => one.dictation.id === id)?.dictation ??
      notes.flatMap((note) => note.recordings).find((one) => one.id === id);
    return recording?.hasAudio ? URL.createObjectURL(hum(recording.levels)) : null;
  },
  get_stats: () => {
    const day = today();
    const totalWords = past.reduce((sum, one) => sum + one.words, day.words);
    const quiet = [...past].reverse().findIndex((one) => one.words === 0);
    return {
      today: day,
      pace: empty ? null : 142,
      minutesSavedToday: saved(day.words),
      totalWords,
      totalMinutesSaved: saved(totalWords),
      streak: empty ? 0 : quiet + (day.words ? 1 : 0),
      bestStreak: empty ? 0 : 21,
      bestStreakSince: empty ? null : `${new Date().getFullYear()}-06-04`,
      milestone: empty ? null : "about as long as The Great Gatsby",
    };
  },
  list_days: ({ from, to }) =>
    [
      ...past.map(({ date, words: count }) => ({
        date,
        words: count,
        dictations: 4,
        seconds: Math.round(count / 2.4),
      })),
      today(),
    ].filter((one) => one.words && one.date >= from && one.date <= to),

  list_notes: ({ text }) =>
    notes
      .filter((note) => `${note.title} ${note.markdown}`.toLowerCase().includes(text.toLowerCase()))
      .sort((a, b) => Number(b.pinned) - Number(a.pinned) || b.updatedAt - a.updatedAt)
      .map(summary),
  get_note: ({ id }) => find(notes, id),
  create_note: blankNote,
  save_note: ({ note }) => {
    const saved = Object.assign(find(notes, note.id), note, { updatedAt: Date.now() });
    emit("changed", "notes");
    return saved;
  },
  pin_note: ({ id, pinned }) => {
    find(notes, id).pinned = pinned;
    emit("changed", "notes");
    return null;
  },
  delete_note: ({ id }) => {
    deletedNotes.push(find(notes, id));
    notes = notes.filter((note) => note.id !== id);
    emit("changed", "notes");
    return null;
  },
  restore_note: ({ id }) => {
    notes = [...notes, ...deletedNotes.filter((note) => note.id === id)];
    deletedNotes = deletedNotes.filter((note) => note.id !== id);
    emit("changed", "notes");
    return null;
  },
  act_on_note: async ({ id, action }) => {
    if (!settings.writing.provider) throw problem("writingModelMissing");
    await new Promise((done) => setTimeout(done, DELAY * 40));
    return NOTE_ACTIONS[action](find(notes, id));
  },
  transcribe_file: async ({ path }) => {
    for (let done = 0; done <= 1; done += 0.1) {
      emit("file-progress", Math.min(1, done));
      await new Promise((next) => setTimeout(next, DELAY * 8));
    }
    const note = blankNote();
    note.title =
      path
        .split(/[/\\]/)
        .pop()
        ?.replace(/\.\w+$/, "") ?? "Recording";
    addToNote(note.id, "This is what was said in the file, in one long paragraph.", speech(40, 8));
    return note;
  },
  export_note: () => null,

  list_words: () => words,
  save_word: ({ word }) => {
    const next = word.id ? word : { ...word, id: newId("w"), createdAt: Date.now() };
    words = word.id ? words.map((old) => (old.id === word.id ? next : old)) : [next, ...words];
    emit("changed", "dictionary");
    return next;
  },
  delete_word: ({ id }) => {
    words = words.filter((word) => word.id !== id);
    emit("changed", "dictionary");
    return null;
  },
  teach_word: ({ heard, word }) => {
    const known = words.find((old) => old.word === word);
    if (known) known.heard = [...new Set([...known.heard, heard])];
    const next = known ?? {
      id: newId("w"),
      word,
      heard: [heard],
      learned: true,
      uses: 0,
      createdAt: Date.now(),
    };
    if (!known) words = [next, ...words];
    emit("changed", "dictionary");
    return next;
  },
  import_words: () => ({ added: 12, skipped: 3 }),
  export_words: () => null,
  list_snippets: () => snippets,
  save_snippet: ({ snippet }) => {
    const next = snippet.id ? snippet : { ...snippet, id: newId("s"), createdAt: Date.now() };
    snippets = snippet.id ? snippets.map((old) => (old.id === snippet.id ? next : old)) : [next, ...snippets];
    emit("changed", "snippets");
    return next;
  },
  delete_snippet: ({ id }) => {
    snippets = snippets.filter((snippet) => snippet.id !== id);
    emit("changed", "snippets");
    return null;
  },
  list_styles: () => styles,
  save_style: ({ style }) => {
    const next = style.id ? style : { ...style, id: newId("y"), builtIn: false };
    styles = style.id
      ? styles.map((old) => (old.id === style.id ? next : old))
      : [...styles.slice(0, -1), next, ...styles.slice(-1)];
    emit("changed", "styles");
    return next;
  },
  delete_style: ({ id }) => {
    styles = styles.filter((style) => style.id !== id || style.builtIn);
    emit("changed", "styles");
    return null;
  },
  preview_style: ({ style, sample: said }) => sample.preview(style, said, settings.writing.provider !== null),

  list_models: () => models,
  download_model: ({ id }) => {
    download(id);
    return null;
  },
  cancel_download: ({ id }) => {
    stopDownload(id);
    setModel(id, { state: "absent" });
    return null;
  },
  delete_model: ({ id }) => {
    setModel(id, { state: "absent", downloadedBytes: 0, secondsPerMinute: null });
    return null;
  },
  list_providers: () => providers,
  save_key: ({ provider, key }) => {
    const { name } = find(providers, provider);
    if (/wrong|bad/.test(key) || key.length < 8)
      return { ok: false, problem: problem("keyRejected", `${name} did not accept this key.`), models: [] };
    providers = providers.map((one) => (one.id === provider ? { ...one, hasKey: true } : one));
    emit("changed", "providers");
    return { ok: true, problem: null, models: sample.providerModels };
  },
  delete_key: ({ provider }) => {
    providers = providers.map((one) => (one.id === provider ? { ...one, hasKey: false } : one));
    emit("changed", "providers");
    return null;
  },
  check_provider: ({ provider }) => {
    const { name, local, reachable, hasKey } = find(providers, provider);
    if (local ? reachable : hasKey)
      return {
        ok: true,
        problem: null,
        models: local ? ["gemma3:4b", "llama3.2:3b"] : sample.providerModels,
      };
    const message = local ? `${name} is not running. Open it and try again.` : `${name} needs a key first.`;
    return { ok: false, problem: problem(local ? "offline" : "keyMissing", message), models: [] };
  },

  list_microphones: () => sample.microphones,
  test_microphone: ({ on }) => {
    session.test(on);
    return null;
  },
  get_permissions: () => permissions,
  request_permission: ({ pane }) => {
    setTimeout(() => allow(pane), 900);
    return null;
  },
  open_system_pane: ({ pane }) => {
    setTimeout(() => allow(pane), 2500);
    return null;
  },
  app_info: () => ({
    version: "1.0.0",
    platform,
    system: { macos: "macOS 27.3", windows: "Windows 11", linux: "GNOME on Wayland" }[platform],
    globalShortcuts: true,
    newPastePermission: platform === "macos",
    dataDir: {
      macos: "~/Library/Application Support/Talx",
      windows: "%APPDATA%\\Talx",
      linux: "~/.local/share/talx",
    }[platform],
    computer: "Apple M3, 16 GB",
  }),
  open_data_folder: () => null,
  export_data: () => null,
  import_data: () => ({ added: 214, skipped: 0 }),
  erase_everything: () => {
    history = [];
    notes = [];
    words = [];
    snippets = [];
    styles = sample.styles();
    for (const what of ["history", "notes", "dictionary", "snippets", "styles", "providers"] as const)
      emit("changed", what);
    return null;
  },
  check_for_update: () => null,
  install_update: () => null,
  show_main: ({ to }) => {
    emit("navigate", { to });
    return null;
  },
  quit: () => null,
  pill_size: () => null,
};

export const backend: Backend = {
  async call(name, args) {
    await new Promise((done) => setTimeout(done, DELAY));
    return structuredClone(await answers[name](args as never)) as never;
  },
  on(event, handler) {
    const all = handlers.get(event) ?? new Set();
    handlers.set(event, all.add(handler as never));
    return () => void all.delete(handler as never);
  },
};

// The pill page holds one state still. Waits a moment so that the page is listening.
const pose = pretend.get("state") as SessionPhase | null;
if (pose && pose !== "idle")
  setTimeout(() => {
    const kind = (pretend.get("problem") ?? "timedOut") as ProblemKind;
    session.pose(pose, (pretend.get("mode") ?? "hold") as SessionMode, problem(kind));
  }, 150);
