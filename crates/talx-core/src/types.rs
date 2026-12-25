//! Every type that crosses the bridge between Rust and the interface.
//!
//! This file is the single source of truth. `cargo test -p talx-core export_bindings`
//! writes `src/lib/bindings.ts` from it; CI fails if the two differ.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! wire_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        #[ts(export, export_to = "bindings.ts")]
        pub enum $name { $($(#[$vm])* $v),+ }
    };
}

macro_rules! wire {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $f:ident : $t:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        #[ts(export, export_to = "bindings.ts")]
        pub struct $name { $($(#[$fm])* pub $f: $t),* }
    };
}

// ───────────────────────────── Settings ─────────────────────────────

wire_enum!(Theme { System, Light, Dark });
wire_enum!(ReadingFont { Commissioner, Hyperlegible });
wire_enum!(MotionPreference { System, Reduced });
wire_enum!(
    /// Where a step runs. `Device` never touches the network.
    Place { Device, Cloud }
);
wire_enum!(
    /// How much Talx changes your words.
    ///
    /// `Off`    exactly what the engine heard.
    /// `Light`  on-device rules: fillers, doubled words, punctuation words, dictionary.
    /// `Medium` a writing model fixes grammar and follows you when you change your mind.
    /// `Strong` a writing model may reorder and shorten for clarity.
    ///
    /// Medium and Strong fall back to the rules when no writing model is set up or it misbehaves.
    Strength { Off, Light, Medium, Strong }
);
wire_enum!(PasteMethod {
    /// Clipboard paste, with the previous clipboard put back.
    Paste,
    /// Synthesised keystrokes, for apps that refuse a paste.
    Type,
    /// Leave the text on the clipboard and say so.
    CopyOnly,
});
wire_enum!(PillVisibility { Always, WhileTalking, Never });
wire_enum!(PillAnchor { Bottom, Top, BottomLeft, BottomRight });
wire_enum!(HistoryRetention { Forever, Days90, Days30, Days7, Day1, Nothing });
wire_enum!(AudioRetention {
    /// Audio is deleted once the words are safe. Kept only when something failed.
    UntilWritten,
    Days7,
    Days30,
    Forever,
});

wire!(AppearanceSettings {
    theme: Theme,
    font: ReadingFont,
    /// 1.0, 1.15, 1.3
    text_scale: f32,
    motion: MotionPreference,
});

wire!(GeneralSettings {
    launch_at_login: bool,
    show_stats: bool,
    /// Your own typing speed; "time saved" is measured against it.
    typing_wpm: u32,
    check_for_updates: bool,
});

wire!(
    /// Shortcut strings use Tauri accelerator syntax ("Alt+Space"), or one of the single
    /// modifier triggers in [`crate::shortcuts::SINGLE_KEYS`] ("RightAlt", "Fn", "Mouse4").
    /// An empty string means the action has no shortcut.
    ShortcutSettings {
        /// Hold to talk; tap once to keep talking hands-free, tap again to stop.
        dictate: String,
        /// Say what to do with the selected text.
        edit_selection: String,
        paste_last: String,
        /// Start a recording straight into a new note.
        quick_note: String,
        /// Only listened to while recording.
        cancel: String,
    }
);

wire!(CaptureSettings {
    /// Device id from `list_microphones`; `None` follows the system.
    microphone: Option<String>,
    /// Use the built-in microphone when the system default is a Bluetooth headset,
    /// so music keeps its quality and the first words are not lost.
    avoid_bluetooth: bool,
    /// Hands-free only: stop after this much silence. 0 never stops by itself.
    stop_after_silence_secs: u32,
    /// "Keep listening": each pause of this length writes what was said so far.
    pause_writes_after_ms: u32,
    sounds: bool,
    /// 0.0 to 1.0
    sound_volume: f32,
    mute_others: bool,
});

wire!(SpeechSettings {
    place: Place,
    /// Id in the local model catalogue.
    local_model: String,
    cloud_provider: ProviderId,
    /// Empty string means the provider's default.
    cloud_model: String,
    /// Languages you speak (BCP 47, "en", "hi"). Empty lets the engine work it out.
    languages: Vec<String>,
    /// Show words in the pill while you talk.
    live_words: bool,
    /// Minutes the model stays in memory after use. 0 unloads at once.
    keep_ready_minutes: u32,
});

wire!(WritingSettings {
    /// `None` means the on-device rules do all the work.
    provider: Option<ProviderId>,
    /// Empty string means the provider's default.
    model: String,
    /// For Ollama, LM Studio and `Custom`; ignored otherwise. Empty means the default.
    base_url: String,
    /// Extra instructions added to every cleanup, in your own words.
    instructions: String,
});

wire!(OutputSettings {
    method: PasteMethod,
    restore_clipboard: bool,
    /// End with a space so the next dictation does not run into this one.
    trailing_space: bool,
    /// "new line", "scratch that", "press enter" and the rest.
    spoken_commands: bool,
});

wire!(PillSettings { show: PillVisibility, anchor: PillAnchor });

wire!(PrivacySettings {
    history: HistoryRetention,
    audio: AudioRetention,
    /// Nothing said in these apps is saved. Bundle ids or exe names.
    private_apps: Vec<String>,
    /// While true, nothing is saved at all.
    private_mode: bool,
});

wire!(NotesSettings {
    /// Also keep every note as a Markdown file in this folder.
    markdown_folder: Option<String>,
});

wire!(Settings {
    onboarding_done: bool,
    general: GeneralSettings,
    appearance: AppearanceSettings,
    shortcuts: ShortcutSettings,
    capture: CaptureSettings,
    speech: SpeechSettings,
    writing: WritingSettings,
    output: OutputSettings,
    pill: PillSettings,
    privacy: PrivacySettings,
    notes: NotesSettings,
});

impl Default for Settings {
    fn default() -> Self {
        Self {
            onboarding_done: false,
            general: GeneralSettings {
                launch_at_login: false,
                show_stats: true,
                typing_wpm: 40,
                check_for_updates: true,
            },
            appearance: AppearanceSettings {
                theme: Theme::System,
                font: ReadingFont::Commissioner,
                text_scale: 1.0,
                motion: MotionPreference::System,
            },
            shortcuts: ShortcutSettings {
                dictate: if cfg!(target_os = "macos") { "Alt+Space" } else { "Ctrl+Shift+Space" }.into(),
                edit_selection: if cfg!(target_os = "macos") { "Alt+Shift+Space" } else { "Ctrl+Alt+Space" }
                    .into(),
                paste_last: if cfg!(target_os = "macos") { "Cmd+Ctrl+V" } else { "Ctrl+Alt+V" }.into(),
                quick_note: String::new(),
                cancel: "Escape".into(),
            },
            capture: CaptureSettings {
                microphone: None,
                avoid_bluetooth: true,
                stop_after_silence_secs: 0,
                pause_writes_after_ms: 1200,
                sounds: true,
                sound_volume: 0.5,
                mute_others: false,
            },
            speech: SpeechSettings {
                place: Place::Device,
                local_model: "parakeet-tdt-0.6b-v3".into(),
                cloud_provider: ProviderId::Groq,
                cloud_model: String::new(),
                languages: vec![],
                live_words: true,
                keep_ready_minutes: 5,
            },
            writing: WritingSettings {
                provider: None,
                model: String::new(),
                base_url: String::new(),
                instructions: String::new(),
            },
            output: OutputSettings {
                method: PasteMethod::Paste,
                restore_clipboard: true,
                trailing_space: true,
                spoken_commands: true,
            },
            pill: PillSettings { show: PillVisibility::Always, anchor: PillAnchor::Bottom },
            privacy: PrivacySettings {
                history: HistoryRetention::Forever,
                audio: AudioRetention::Days7,
                private_apps: vec![],
                private_mode: false,
            },
            notes: NotesSettings { markdown_folder: None },
        }
    }
}

// ───────────────────────────── Session ─────────────────────────────

wire_enum!(SessionMode {
    /// Key held down; released to finish.
    Hold,
    /// Started with a tap or a click; stopped the same way.
    HandsFree,
    /// Writes at every pause until told to stop.
    KeepListening,
    /// Into a note.
    Note,
    /// The words are an instruction for the selected text.
    Edit,
    /// Onboarding and the microphone test: nothing is saved or pasted.
    Practice,
});
wire_enum!(SessionPhase {
    Idle,
    /// The microphone is opening. Never shown as "listening" until real sound arrives.
    Starting,
    Listening,
    /// Notes only.
    Paused,
    /// Speech to words.
    Hearing,
    /// Words to text.
    Tidying,
    Written,
    /// Finished, but the text is on the clipboard instead of in the app.
    Copied,
    NothingHeard,
    Cancelled,
    Failed,
});
wire_enum!(ProblemKind {
    MicrophoneDenied,
    MicrophoneMissing,
    MicrophoneSilent,
    ModelMissing,
    ModelBroken,
    KeyMissing,
    KeyRejected,
    QuotaReached,
    Offline,
    TimedOut,
    WritingModelMissing,
    NothingSelected,
    PasteBlocked,
    SecureField,
    ElevatedWindow,
    StorageFull,
    Unknown,
});

wire!(
    /// Something went wrong, in words a person can act on.
    Problem {
        kind: ProblemKind,
        /// "The microphone is switched off for Talx."
        message: String,
        /// "Open System Settings" and so on; the interface decides what the button does from `kind`.
        action: Option<String>,
    }
);

wire!(LiveWords {
    /// Will not change any more.
    settled: String,
    /// Still being worked out.
    moving: String,
});

wire!(
    /// The whole truth about the current recording. Sent on every change.
    SessionState {
        phase: SessionPhase,
        mode: SessionMode,
        /// Unix ms when sound first arrived.
        #[ts(type = "number | null")]
        started_at: Option<i64>,
        live: Option<LiveWords>,
        /// Set once finished.
        dictation_id: Option<String>,
        words: Option<u32>,
        /// The app the text went to.
        app_name: Option<String>,
        note_id: Option<String>,
        problem: Option<Problem>,
        /// Unix ms until which "Undo" works after a cancel.
        #[ts(type = "number | null")]
        undo_until: Option<i64>,
    }
);

impl Default for SessionState {
    fn default() -> Self {
        Self {
            phase: SessionPhase::Idle,
            mode: SessionMode::Hold,
            started_at: None,
            live: None,
            dictation_id: None,
            words: None,
            app_name: None,
            note_id: None,
            problem: None,
            undo_until: None,
        }
    }
}

// ───────────────────────────── History ─────────────────────────────

wire_enum!(DictationStatus {
    /// Audio is on disk, words are not there yet. Found at launch after a crash.
    Pending,
    Done,
    Failed,
    Cancelled,
});
wire_enum!(Delivery { Pasted, Typed, Copied, Note, Nowhere });

wire!(AppRef {
    /// Bundle id on macOS, lower-case exe name on Windows, WM_CLASS on Linux.
    id: String,
    name: String,
});

wire!(Dictation {
    id: String,
    #[ts(type = "number")]
    created_at: i64,
    duration_ms: u32,
    /// What the engine heard.
    raw: String,
    /// What Talx wrote.
    text: String,
    words: u32,
    status: DictationStatus,
    problem: Option<Problem>,
    app: Option<AppRef>,
    style_id: Option<String>,
    strength: Strength,
    /// "Parakeet v3", "Groq Whisper"
    engine: String,
    engine_place: Place,
    language: Option<String>,
    delivery: Delivery,
    /// One loudness byte, 20 a second. Draws the print without the audio.
    levels: Vec<u8>,
    has_audio: bool,
    note_id: Option<String>,
});

wire_enum!(MarkKind { Same, Removed, Added });
wire_enum!(ChangeReason {
    Filler,
    Repeat,
    Correction,
    Number,
    Capitals,
    Dictionary,
    Command,
    Snippet,
    Wording,
});

wire!(
    /// A run of text for the marked-up view. Concatenating every run that is not
    /// `Removed` gives the final text exactly, spaces included.
    Mark {
        kind: MarkKind,
        text: String,
        /// Links the run to a [`Change`]; `None` for `Same`.
        change: Option<u32>,
    }
);

wire!(
    /// One line in "what changed", which can be put back.
    Change {
        id: u32,
        reason: ChangeReason,
        /// Short examples, already ordered: ("um, so, like", "") or ("daniel", "Ilya").
        before: String,
        after: String,
        count: u32,
    }
);

wire!(DictationDetail {
    dictation: Dictation,
    marks: Vec<Mark>,
    changes: Vec<Change>,
    /// Set when a writing model's answer was thrown away, and why.
    guard: Option<String>,
});

wire!(DictationQuery {
    /// Full-text search; empty matches everything.
    text: String,
    /// Return entries created before this time (unix ms); `None` starts at the newest.
    #[ts(type = "number | null")]
    before: Option<i64>,
    /// Return entries created at or after this time.
    #[ts(type = "number | null")]
    since: Option<i64>,
    limit: u32,
});

wire!(DayTotal {
    /// Local date, "2026-12-24".
    date: String,
    words: u32,
    dictations: u32,
    seconds: u32,
});

wire!(Stats {
    today: DayTotal,
    /// Words per minute over the last 30 days; `None` until there is enough speech.
    pace: Option<u32>,
    /// Against the typing speed in settings.
    minutes_saved_today: u32,
    #[ts(type = "number")]
    total_words: u64,
    #[ts(type = "number")]
    total_minutes_saved: u64,
    streak: u32,
    best_streak: u32,
    /// First day of the best streak.
    best_streak_since: Option<String>,
    /// "about as long as The Great Gatsby"
    milestone: Option<String>,
});

// ───────────────────────────── Notes ─────────────────────────────

wire!(NoteSummary {
    id: String,
    title: String,
    preview: String,
    #[ts(type = "number")]
    created_at: i64,
    #[ts(type = "number")]
    updated_at: i64,
    pinned: bool,
    /// Levels of the first recording, for the small print. Empty when typed.
    levels: Vec<u8>,
});

wire!(NoteRecording {
    id: String,
    #[ts(type = "number")]
    created_at: i64,
    duration_ms: u32,
    levels: Vec<u8>,
    has_audio: bool,
    transcript: String,
});

wire!(Note {
    id: String,
    title: String,
    /// TipTap document as JSON text. Empty string for a new note.
    doc: String,
    /// The same note as Markdown; written by the interface together with `doc`.
    markdown: String,
    #[ts(type = "number")]
    created_at: i64,
    #[ts(type = "number")]
    updated_at: i64,
    pinned: bool,
    recordings: Vec<NoteRecording>,
});

wire!(NoteSave { id: String, title: String, doc: String, markdown: String });
wire_enum!(NoteAction { Tidy, Summarise, FindTodos });

// ───────────────────────────── Dictionary, snippets, styles ─────────────────────────────

wire!(Word {
    id: String,
    /// How it must be written: "Priya", "kubectl".
    word: String,
    /// What the engine tends to hear instead: ["pria", "cube control"].
    heard: Vec<String>,
    /// Added from a correction rather than by hand.
    learned: bool,
    uses: u32,
    #[ts(type = "number")]
    created_at: i64,
});

wire!(Snippet {
    id: String,
    /// What you say: "my email".
    say: String,
    /// What gets written. Understands {date}, {time}, {clipboard}.
    write: String,
    uses: u32,
    #[ts(type = "number")]
    created_at: i64,
});

wire!(Style {
    id: String,
    name: String,
    /// Email, Chat, Code and Everything else cannot be deleted.
    built_in: bool,
    strength: Strength,
    /// Apps this style applies to. Bundle ids or exe names. Empty for "Everything else".
    apps: Vec<AppRef>,
    /// Extra instructions for the writing model.
    instructions: String,
    /// Drop the full stop at the end of a single sentence, as people do in chat.
    drop_final_stop: bool,
    /// Start sentences in lower case.
    lower_case: bool,
    /// Press Enter afterwards.
    press_enter: bool,
});

wire!(ImportReport { added: u32, skipped: u32 });
wire!(StylePreview { marks: Vec<Mark>, text: String });

// ───────────────────────────── Engines ─────────────────────────────

wire_enum!(ModelState { Absent, Downloading, Checking, Ready, Broken });

wire!(LocalModel {
    id: String,
    name: String,
    /// One plain sentence.
    blurb: String,
    #[ts(type = "number")]
    size_bytes: u64,
    /// BCP 47 codes; empty means about 100.
    languages: Vec<String>,
    language_note: String,
    licence: String,
    credit: String,
    recommended: bool,
    state: ModelState,
    #[ts(type = "number")]
    downloaded_bytes: u64,
    /// Seconds this computer needs for a minute of speech; `None` until measured.
    seconds_per_minute: Option<f32>,
    /// Shows words while you talk without a second pass.
    streaming: bool,
});

wire_enum!(ProviderId {
    Groq,
    Openai,
    Deepgram,
    Elevenlabs,
    Assemblyai,
    Soniox,
    Mistral,
    Gemini,
    Anthropic,
    Openrouter,
    Ollama,
    LmStudio,
    LlamaServer,
    Custom,
});

wire!(Provider {
    id: ProviderId,
    name: String,
    /// "Fast, with 100 free requests a day."
    blurb: String,
    speech: bool,
    writing: bool,
    /// Runs on this computer.
    local: bool,
    needs_key: bool,
    has_key: bool,
    /// Local servers: answered just now.
    reachable: Option<bool>,
    key_url: Option<String>,
    default_speech_model: Option<String>,
    default_writing_model: Option<String>,
});

wire!(KeyCheck { ok: bool, problem: Option<Problem>, models: Vec<String> });

// ───────────────────────────── System ─────────────────────────────

wire_enum!(Platform { Macos, Windows, Linux });
wire_enum!(MicAccess { Granted, NotAsked, Denied });
wire_enum!(TypeAccess {
    /// Can write into any app.
    Full,
    /// macOS 27.3 "Choose Apps": only the apps the user picked.
    Limited,
    /// Text goes to the clipboard instead.
    None,
});

wire!(Permissions {
    microphone: MicAccess,
    typing: TypeAccess,
    /// Needed on macOS only for single-key triggers such as Right Option.
    key_listening: bool,
});

wire_enum!(SystemPane { Microphone, Typing, KeyListening, Keyboard });

wire!(Microphone { id: String, name: String, is_default: bool, bluetooth: bool, built_in: bool });

wire!(AppInfo {
    version: String,
    platform: Platform,
    /// "macOS 27.3", "Windows 11", "GNOME on Wayland"
    system: String,
    /// False on Wayland desktops that keep global shortcuts to themselves.
    global_shortcuts: bool,
    /// macOS 27.3 and later word the paste permission differently.
    new_paste_permission: bool,
    data_dir: String,
    computer: String,
});

wire!(ShortcutCheck {
    ok: bool,
    /// "macOS uses this for Spotlight."
    reason: Option<String>,
});

wire!(UpdateInfo { version: String, notes: String });

// ───────────────────────────── Events ─────────────────────────────

wire_enum!(Changed {
    History,
    Notes,
    Dictionary,
    Snippets,
    Styles,
    Models,
    Providers,
    Permissions,
    Microphones
});

wire!(
    /// Asks the main window to show a place: "home", "notes/<id>", "settings/voice", "search".
    Navigate { to: String }
);
