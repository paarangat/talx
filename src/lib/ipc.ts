// The whole conversation between the interface and the app.
//
// Types come from Rust (`bindings.ts` is generated). Every command here exists in
// `src-tauri/src/commands.rs` under the same snake_case name; a test compares the two lists.
// In a plain browser the mock in `src/mock` answers instead, so the interface can be built,
// tested and photographed without the app.

import type {
  AppInfo,
  AppRef,
  Changed,
  DayTotal,
  Dictation,
  DictationDetail,
  DictationQuery,
  ImportReport,
  KeyCheck,
  LocalModel,
  Microphone,
  Navigate,
  Note,
  NoteAction,
  NoteSave,
  NoteSummary,
  Permissions,
  Problem,
  Provider,
  ProviderId,
  SessionMode,
  SessionState,
  Settings,
  ShortcutCheck,
  Snippet,
  Stats,
  Strength,
  Style,
  StylePreview,
  SystemPane,
  UpdateInfo,
  Word,
} from "./bindings";

export type * from "./bindings";

/** Command name → its arguments and answer. */
export interface Commands {
  // Settings
  get_settings: [Record<string, never>, Settings];
  save_settings: [{ settings: Settings }, Settings];
  /** `action` is a key of ShortcutSettings; its current value is ignored in the clash check. */
  check_shortcut: [{ action: string; keys: string }, ShortcutCheck];
  /** While the settings page waits for a new shortcut, the old ones must not fire. */
  pause_shortcuts: [{ paused: boolean }, null];
  list_running_apps: [Record<string, never>, AppRef[]];

  // Talking
  session_state: [Record<string, never>, SessionState];
  /** `noteId` only with mode "note"; null there means a new note. */
  start_dictation: [{ mode: SessionMode; noteId: string | null }, null];
  stop_dictation: [Record<string, never>, null];
  cancel_dictation: [Record<string, never>, null];
  /** Within eight seconds of a cancel. */
  undo_cancel: [Record<string, never>, null];
  pause_dictation: [{ paused: boolean }, null];
  /** Puts the finished or failed pill away. */
  dismiss_session: [Record<string, never>, null];

  // History
  list_dictations: [{ query: DictationQuery }, Dictation[]];
  get_dictation: [{ id: string }, DictationDetail];
  set_dictation_text: [{ id: string; text: string }, DictationDetail];
  put_back: [{ id: string; changeId: number }, DictationDetail];
  /** Hear it again from the saved recording, with today's settings. */
  retry_dictation: [{ id: string }, DictationDetail];
  /** Tidy the same words again, more or less. */
  restyle_dictation: [{ id: string; strength: Strength }, DictationDetail];
  copy_text: [{ text: string }, null];
  /** Hides Talx and writes the text into the app behind it. */
  paste_dictation: [{ id: string }, null];
  delete_dictations: [{ ids: string[] }, null];
  restore_dictations: [{ ids: string[] }, null];
  clear_history: [Record<string, never>, null];
  /** Path for `convertFileSrc`, or null when the recording is gone. Dictations and note recordings. */
  recording_path: [{ id: string }, string | null];
  get_stats: [Record<string, never>, Stats];
  /** Local dates, inclusive, oldest first, only days with words. */
  list_days: [{ from: string; to: string }, DayTotal[]];

  // Notes
  list_notes: [{ text: string }, NoteSummary[]];
  get_note: [{ id: string }, Note];
  create_note: [Record<string, never>, Note];
  save_note: [{ note: NoteSave }, Note];
  pin_note: [{ id: string; pinned: boolean }, null];
  delete_note: [{ id: string }, null];
  restore_note: [{ id: string }, null];
  /** Markdown back. Needs a writing model; fails with kind "writingModelMissing" otherwise. */
  act_on_note: [{ id: string; action: NoteAction }, string];
  /** Turns a sound file into a new note. Progress arrives as `file-progress` events. */
  transcribe_file: [{ path: string }, Note];
  export_note: [{ id: string; path: string }, null];

  // Dictionary, snippets, styles
  list_words: [Record<string, never>, Word[]];
  /** Empty id creates. */
  save_word: [{ word: Word }, Word];
  delete_word: [{ id: string }, null];
  teach_word: [{ heard: string; word: string }, Word];
  import_words: [{ path: string }, ImportReport];
  export_words: [{ path: string }, null];
  list_snippets: [Record<string, never>, Snippet[]];
  save_snippet: [{ snippet: Snippet }, Snippet];
  delete_snippet: [{ id: string }, null];
  list_styles: [Record<string, never>, Style[]];
  save_style: [{ style: Style }, Style];
  delete_style: [{ id: string }, null];
  preview_style: [{ style: Style; sample: string }, StylePreview];

  // Models and providers
  list_models: [Record<string, never>, LocalModel[]];
  /** Returns at once; progress arrives as `model` events. */
  download_model: [{ id: string }, null];
  cancel_download: [{ id: string }, null];
  delete_model: [{ id: string }, null];
  list_providers: [Record<string, never>, Provider[]];
  /** Checks the key first and stores it only when the provider accepts it. */
  save_key: [{ provider: ProviderId; key: string }, KeyCheck];
  delete_key: [{ provider: ProviderId }, null];
  check_provider: [{ provider: ProviderId; baseUrl: string }, KeyCheck];

  // Microphone and system
  list_microphones: [Record<string, never>, Microphone[]];
  /** Sends `level` events until turned off, the window closes, or a recording starts. */
  test_microphone: [{ on: boolean }, null];
  get_permissions: [Record<string, never>, Permissions];
  request_permission: [{ pane: SystemPane }, null];
  open_system_pane: [{ pane: SystemPane }, null];
  app_info: [Record<string, never>, AppInfo];
  open_data_folder: [Record<string, never>, null];
  export_data: [{ path: string }, null];
  import_data: [{ path: string }, ImportReport];
  /** History, notes, dictionary, snippets, styles, recordings and keys. Models stay. */
  erase_everything: [Record<string, never>, null];
  check_for_update: [Record<string, never>, UpdateInfo | null];
  /** Downloads, installs and restarts. */
  install_update: [Record<string, never>, null];
  /** `to` as in Navigate: "home", "home/<dictation id>", "notes/<id>", "settings/voice", "search". */
  show_main: [{ to: string }, null];
  /** Ends Talx, after what is being said or written is safe. */
  quit: [Record<string, never>, null];

  // Pill window only
  /** The window is always exactly as large as what it shows, so nothing around it is blocked. */
  pill_size: [{ width: number; height: number }, null];
}

/** Event name → payload. */
export interface Events {
  session: SessionState;
  /** Loudness 0 to 255, 20 times a second, while recording or testing the microphone. */
  level: number;
  /** The microphone being tested cannot be opened, or stopped working. */
  "test-failed": Problem;
  settings: Settings;
  changed: Changed;
  model: LocalModel;
  permissions: Permissions;
  navigate: Navigate;
  "file-progress": number;
}

/** Commands fail with a `Problem`. */
export type { Problem } from "./bindings";

export type CommandName = keyof Commands;
type Args<K extends CommandName> = Commands[K][0];
type Rest<K extends CommandName> = Args<K> extends Record<string, never> ? [] : [Args<K>];

export interface Backend {
  call<K extends CommandName>(name: K, args: Args<K>): Promise<Commands[K][1]>;
  on<E extends keyof Events>(event: E, handler: (payload: Events[E]) => void): () => void;
}

const inApp = "__TAURI_INTERNALS__" in window;

const app: Backend = {
  async call(name, args) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke(name, args as Record<string, unknown>);
  },
  on(event, handler) {
    let stop: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/event").then(async ({ listen }) => {
      const unlisten = await listen(event, (e) => handler(e.payload as never));
      if (gone) unlisten();
      else stop = unlisten;
    });
    return () => {
      gone = true;
      stop?.();
    };
  },
};

let mock: Promise<Backend> | undefined;
const getMock = () => (mock ??= import("../mock").then((m) => m.backend));

const browser: Backend = {
  async call(name, args) {
    return (await getMock()).call(name, args);
  },
  on(event, handler) {
    let stop: (() => void) | undefined;
    let gone = false;
    getMock().then((m) => {
      if (!gone) stop = m.on(event, handler);
    });
    return () => {
      gone = true;
      stop?.();
    };
  },
};

const backend = inApp ? app : browser;

export function call<K extends CommandName>(name: K, ...args: Rest<K>): Promise<Commands[K][1]> {
  return backend.call(name, (args[0] ?? {}) as Args<K>);
}

export function on<E extends keyof Events>(event: E, handler: (payload: Events[E]) => void): () => void {
  return backend.on(event, handler);
}
