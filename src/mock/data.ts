import type {
  Dictation,
  LocalModel,
  Microphone,
  Note,
  Platform,
  Provider,
  Settings,
  Snippet,
  Style,
  Word,
} from "../lib/bindings";
import { fromText, type Tidied, type Token, tidied } from "./marks";
import { random, speech } from "./voice";

// Sample content. It starts over with every reload.

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const APPS: Record<string, string> = {
  Slack: "com.tinyspeck.slackmacgap",
  Gmail: "com.google.chrome.gmail",
  Linear: "com.linear",
  Notion: "notion.id",
  Cursor: "com.todesktop.cursor",
  Terminal: "com.apple.terminal",
  Mail: "com.apple.mail",
  Messages: "com.apple.mobilesms",
  Safari: "com.apple.safari",
  "1Password": "com.1password.1password",
};
export const app = (name: string) => ({ id: APPS[name] ?? name.toLowerCase(), name });
export const runningApps = Object.keys(APPS).map(app);

/** One dictation with everything that can happen in it. */
const LONG: Token[] = [
  ["hi", "Hi", 4],
  ["priya", "Priya,", 4],
  ["um so", "", 1],
  ["i", "I", 4],
  "looked at",
  ["the", "", 5],
  "the numbers and we're",
  ["like", "", 1],
  ["twelve percent", "12%", 3],
  "over on",
  ["hosting", "hosting.", 4],
  ["uh", "", 1],
  ["can", "Can", 4],
  "you ask",
  ["daniel no sorry", "", 2],
  ["ilya", "Ilya", 4],
  "to send me the",
  ["june", "June", 4],
  "invoice before",
  ["thursday", "Thursday?", 4],
  ["and", "And", 4],
  ["also", "", 1],
  "thanks for covering",
  ["yesterday", "yesterday.", 4],
];
const long = () =>
  tidied(LONG, [
    { id: 1, reason: "filler", before: "um so, like, uh, also", after: "", count: 4 },
    { id: 2, reason: "correction", before: "daniel", after: "Ilya", count: 1 },
    { id: 3, reason: "number", before: "twelve percent", after: "12%", count: 1 },
    { id: 5, reason: "repeat", before: "the the", after: "the", count: 1 },
    { id: 4, reason: "capitals", before: "", after: "", count: 10 },
  ]);

type Line = [minute: number, words: number, app: string, text: string];
const TODAY: Line[] = [
  [
    946,
    28,
    "Slack",
    "Running five minutes late, start without me. The deck is in the channel, and slide nine still needs a number from finance.",
  ],
  [
    920,
    214,
    "Gmail",
    "Thanks for sending the contract over. Two things before we sign. The notice period should be sixty days instead of thirty, and clause four still names the old company.",
  ],
  [881, 28, "Gmail", ""],
  [
    857,
    74,
    "Linear",
    "Open a note, start recording, then switch microphone in system settings. The level goes flat but the timer keeps counting, so people think it is still listening.",
  ],
  [
    835,
    19,
    "Slack",
    "Yes, that works for me. Can we move it to half past four so Jonas can join from the train?",
  ],
  [
    782,
    168,
    "Notion",
    "What we learned from the first ten calls. Nobody asked about price. Seven people asked where the audio goes, and four had already been told no by their IT team.",
  ],
  [
    708,
    52,
    "Cursor",
    "Rewrite this function so it returns early when the list is empty, keep the public signature the same, and add one test for the case where every item is a duplicate.",
  ],
  [
    691,
    36,
    "Terminal",
    "Stop the overlay from stealing focus when a full screen app is open on the second display.",
  ],
  [
    656,
    97,
    "Gmail",
    "Hi Tom, the short answer is yes, you can keep using your own key. The longer answer is that the key never leaves your keychain, so when you change laptops you add it again.",
  ],
  [
    620,
    141,
    "Cursor",
    "Let me explain what this module is supposed to do before you change it. It takes the raw level from the microphone, smooths it, and hands the interface about twenty values a second.",
  ],
  [598, 18, "Slack", "Merged. The nightly build should pick it up around six."],
  [
    574,
    63,
    "Linear",
    "The export button ignores the date filter. I would expect it to export what I can see on screen.",
  ],
  [
    552,
    241,
    "Gmail",
    "Hi Marta, here is where the renovation stands. The electrician finished the first floor on Tuesday and passed the inspection. The kitchen is waiting on the tiles.",
  ],
  [
    527,
    61,
    "Notion",
    "Three things for today. Reply to Priya about the contract, finish the reconnect fix, and book the train for the fourth.",
  ],
];
const YESTERDAY: Line[] = [
  [
    1042,
    132,
    "Gmail",
    "Hi Leila, I have read the second draft twice and I think it is nearly there. The opening is much stronger. My one worry is the section on tides.",
  ],
  [1010, 24, "Cursor", "Add a guard so the level meter stops when the window is hidden."],
  [
    934,
    87,
    "Slack",
    "Quick summary for anyone who missed it. We ship on the ninth, the Windows certificate is sorted, and the only open question is whether notes sync.",
  ],
  [745, 23, "Slack", "No rush on this one. Whenever you are back at your desk is fine."],
];

export interface Entry {
  dictation: Dictation;
  tidied: Tidied;
}

export function entry(
  createdAt: number,
  words: number,
  appName: string | null,
  tidy: Tidied,
  seed: number,
): Entry {
  const seconds = (words / 142) * 60;
  return {
    tidied: tidy,
    dictation: {
      id: `d${seed}`,
      createdAt,
      durationMs: Math.round(seconds * 1000),
      raw: tidy.raw,
      text: tidy.text,
      words,
      status: "done",
      problem: null,
      app: appName ? app(appName) : null,
      styleId: "email",
      strength: "light",
      engine: "Parakeet v3",
      enginePlace: "device",
      language: "en",
      delivery: appName ? "pasted" : "nowhere",
      levels: speech(seconds, seed),
      hasAudio: true,
      noteId: null,
    },
  };
}

/** Newest first. `today` is how many to pretend for today. */
export function history(today: number, now = Date.now()): Entry[] {
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  // The sample day runs from 8:47 to 15:46. It is squeezed to fit when it is still early.
  const newest = Math.max(midnight + 1000, now - 6 * MINUTE);
  const pace = Math.min(1, (newest - midnight) / (430 * MINUTE));
  const at = (minute: number) => newest - (946 - minute) * MINUTE * pace;
  const next = random(77);
  const lines: Line[] =
    today <= TODAY.length
      ? TODAY.slice(0, today)
      : Array.from({ length: today }, (_, i) => {
          const line = TODAY[Math.floor(next() * TODAY.length)]!;
          return [
            946 - (i * 419) / today - next() * 3,
            Math.round(9 + next() ** 2.4 * 225),
            line[2],
            line[3],
          ];
        });
  const all = lines.map(([minute, words, name, text], i) =>
    entry(at(minute), words, name, text ? fromText(text, "um") : long(), 300 + i * 17),
  );
  // Forty earlier days, a few dictations each, so that paging and headings can be seen.
  for (let ago = 1; ago <= 40 && today; ago++) {
    YESTERDAY.slice(ago % 3).forEach(([minute, words, name, text], i) => {
      const day = new Date(midnight - ago * DAY + HOUR * 3).setHours(0, 0, 0, 0);
      all.push(entry(day + minute * MINUTE, words, name, fromText(text, "so"), 1000 * ago + i * 13));
    });
  }
  return all;
}

const paragraph = (text: string) => ({ type: "paragraph", content: [{ type: "text", text }] });

export function notes(now = Date.now()): Note[] {
  const list: [string, number, string[]][] = [
    [
      "Thursday call with Marta",
      2 * HOUR,
      [
        "The tiles arrive on the ninth, so the floor can start the week after. Marta wants the kitchen cleared by the Friday before, including the shelves by the window.",
        "The electrician has passed the first floor. He needs a decision about the outdoor socket this week, because the wall gets closed on Monday.",
      ],
    ],
    [
      "Chapter three, loose thoughts",
      DAY,
      ["The keeper is the only person who sees every tide. That has to matter by the end."],
    ],
    [
      "Release, what is left",
      3 * DAY,
      ["Signing on Windows, the undo timer, and a first look at notes on Linux."],
    ],
    [
      "Questions for the physio",
      4 * DAY,
      ["Ask about the wrist splint at night, and whether twenty minute blocks are still the right length."],
    ],
    [
      "Talk for the library, opening",
      7 * DAY,
      ["Start with the tide tables. Pass the real book around before saying anything."],
    ],
    ["Shopping, long list", 9 * DAY, ["Oat milk, rye flour, two lemons, dishwasher salt, the good candles."]],
  ];
  return list.map(([title, ago, paragraphs], i) => ({
    id: `n${i + 1}`,
    title,
    doc: JSON.stringify({ type: "doc", content: paragraphs.map(paragraph) }),
    markdown: paragraphs.join("\n\n"),
    createdAt: now - ago,
    updatedAt: now - ago,
    pinned: false,
    recordings:
      i === 0
        ? [
            {
              id: "r1",
              createdAt: now - ago,
              durationMs: 94_000,
              levels: speech(94, 12),
              hasAudio: true,
              transcript: paragraphs.join(" "),
            },
          ]
        : [],
  }));
}

export function words(now = Date.now()): Word[] {
  const list: [string, string[], boolean][] = [
    ["Talx", ["talks app"], false],
    ["Priya Raman", ["priya raman", "pria rahman"], false],
    ["Postgres", ["post gress"], false],
    ["Ilya", ["ilya", "elia"], true],
    ["Tauri", ["tory"], false],
    ["Siân", ["sean"], true],
    ["JSON file", ["jason file"], false],
    ["Dr Okafor", ["doctor okafor"], false],
  ];
  return list.map(([word, heard, learned], i) => ({
    id: `w${i + 1}`,
    word,
    heard,
    learned,
    uses: 40 - i * 5,
    createdAt: now - i * DAY,
  }));
}

export function snippets(now = Date.now()): Snippet[] {
  const list: [string, string][] = [
    ["my address", "Flat 4, 18 Harbour Row\nWhitby YO21 3PU"],
    ["meeting link", "https://meet.example.com/harbour"],
    ["sign off", "Best wishes,\nPaula"],
    ["bug report", "What I did:\nWhat I expected:\nWhat happened instead:"],
  ];
  return list.map(([say, write], i) => ({
    id: `s${i + 1}`,
    say,
    write,
    uses: 12 - i * 3,
    createdAt: now - i * DAY,
  }));
}

export function styles(): Style[] {
  const style = (
    id: string,
    name: string,
    strength: Style["strength"],
    apps: string[],
    more: Partial<Style> = {},
  ) => ({
    id,
    name,
    builtIn: true,
    strength,
    apps: apps.map(app),
    instructions: "",
    dropFinalStop: false,
    lowerCase: false,
    pressEnter: false,
    ...more,
  });
  return [
    style("email", "Email", "medium", ["Mail", "Gmail"]),
    style("chat", "Chat", "light", ["Slack", "Messages"], { dropFinalStop: true }),
    style("code", "Code", "light", ["Cursor", "Terminal"]),
    style("default", "Everything else", "light", []),
  ];
}

const EUROPE = "bg cs da de el en es et fi fr hr hu it lt lv mt nl pl pt ro ru sk sl sv uk".split(" ");
const NEMOTRON = "ar bg cs da de en es et fi fr hi hr hu it ja ko nb nl pl pt ro ru sk sv tr uk vi zh".split(
  " ",
);
const COHERE = "ar de el en es fr it ja ko nl pl pt vi zh".split(" ");

/** The same models as crates/talx-engine/src/local/catalog.rs. A test compares the two. */
export function models(): LocalModel[] {
  const model = (
    id: string,
    name: string,
    blurb: string,
    sizeBytes: number,
    languages: string[],
    languageNote: string,
    licence: string,
    credit: string,
    more: Partial<LocalModel> = {},
  ): LocalModel => ({
    id,
    name,
    blurb,
    sizeBytes,
    languages,
    languageNote,
    licence,
    credit,
    recommended: false,
    state: "absent",
    downloadedBytes: 0,
    secondsPerMinute: null,
    streaming: false,
    ...more,
  });
  return [
    model(
      "parakeet-tdt-0.6b-v3",
      "Parakeet v3",
      "Fast and accurate on almost any computer. The best start for English and other European languages.",
      485_425_504,
      EUROPE,
      "25 European languages",
      "CC BY 4.0",
      "Parakeet TDT 0.6B v3 by NVIDIA",
      { recommended: true, state: "ready", downloadedBytes: 485_425_504, secondsPerMinute: 2.1 },
    ),
    model(
      "nemotron-3.5-asr-streaming-0.6b",
      "Nemotron 3.5",
      "The best choice for Hindi, and for switching between Hindi and English in one sentence.",
      495_831_520,
      NEMOTRON,
      "28 languages, including Hindi",
      "OpenMDW 1.1",
      "Nemotron 3.5 ASR Streaming 0.6B by NVIDIA",
      { streaming: true },
    ),
    model(
      "whisper-large-v3-turbo",
      "Whisper Large v3 Turbo",
      "Knows the most languages. Quick on a Mac with Apple silicon, slow on most other computers.",
      619_628_096,
      [],
      "About 100 languages",
      "MIT",
      "Whisper Large v3 Turbo by OpenAI",
    ),
    model(
      "cohere-transcribe-2.0-nano",
      "Cohere Nano",
      "The fastest one, good for older laptops. Also knows Arabic, Chinese, Japanese, Korean and Vietnamese.",
      334_728_224,
      COHERE,
      "14 languages",
      "Apache 2.0",
      "Transcribe 2.0 Nano by Cohere",
    ),
    model(
      "whisper-small",
      "Whisper Small",
      "Many languages in a smaller download. Less exact than the large one.",
      269_751_136,
      [],
      "About 100 languages",
      "Apache 2.0",
      "Whisper Small by OpenAI",
    ),
    model(
      "whisper-base",
      "Whisper Base",
      "Very small and light on memory. For old computers and simple English.",
      84_962_880,
      [],
      "About 100 languages, best at the large ones",
      "Apache 2.0",
      "Whisper Base by OpenAI",
    ),
  ];
}

export function providers(): Provider[] {
  const online = (
    id: Provider["id"],
    name: string,
    blurb: string,
    keyUrl: string,
    speechModel: string | null,
    writingModel: string | null,
  ): Provider => ({
    id,
    name,
    blurb,
    speech: speechModel !== null,
    writing: writingModel !== null,
    local: false,
    needsKey: true,
    hasKey: false,
    reachable: null,
    keyUrl,
    defaultSpeechModel: speechModel,
    defaultWritingModel: writingModel,
  });
  const local = (id: Provider["id"], name: string, blurb: string, reachable: boolean): Provider => ({
    ...online(id, name, blurb, "", null, ""),
    local: true,
    needsKey: false,
    reachable,
    keyUrl: null,
    defaultWritingModel: null,
  });
  return [
    online(
      "groq",
      "Groq",
      "Very fast, with a free allowance.",
      "https://console.groq.com/keys",
      "whisper-large-v3-turbo",
      "openai/gpt-oss-20b",
    ),
    online(
      "openai",
      "OpenAI",
      "Speech and writing with one key.",
      "https://platform.openai.com/api-keys",
      "gpt-4o-transcribe",
      "gpt-5-mini",
    ),
    online(
      "deepgram",
      "Deepgram",
      "Shows the words while you talk.",
      "https://console.deepgram.com",
      "nova-3",
      null,
    ),
    online(
      "elevenlabs",
      "ElevenLabs",
      "Good with accents and noisy rooms.",
      "https://elevenlabs.io/app/settings/api-keys",
      "scribe_v2",
      null,
    ),
    online(
      "assemblyai",
      "AssemblyAI",
      "Good with long recordings.",
      "https://www.assemblyai.com/app/api-keys",
      "universal-3-pro",
      null,
    ),
    online(
      "soniox",
      "Soniox",
      "Many languages in one sentence.",
      "https://console.soniox.com",
      "stt-async-v4",
      null,
    ),
    online(
      "mistral",
      "Mistral",
      "Runs in Europe.",
      "https://console.mistral.ai/api-keys",
      "voxtral-mini-latest",
      "mistral-small-latest",
    ),
    online(
      "gemini",
      "Google Gemini",
      "Speech and writing with one key.",
      "https://aistudio.google.com/apikey",
      "gemini-flash-latest",
      "gemini-flash-latest",
    ),
    online(
      "anthropic",
      "Anthropic",
      "Careful rewriting.",
      "https://console.anthropic.com/settings/keys",
      null,
      "claude-haiku-4-5",
    ),
    online(
      "openrouter",
      "OpenRouter",
      "One key for many models.",
      "https://openrouter.ai/keys",
      null,
      "openai/gpt-oss-20b",
    ),
    local("ollama", "Ollama", "Runs on this computer.", true),
    local("lmStudio", "LM Studio", "Runs on this computer.", false),
    local("llamaServer", "llama.cpp server", "Runs on this computer.", false),
    {
      ...local("custom", "Another address", "Anything that speaks the OpenAI format.", false),
      reachable: null,
    },
  ];
}

export const microphones: Microphone[] = [
  { id: "built-in", name: "MacBook Pro Microphone", isDefault: true, bluetooth: false, builtIn: true },
  { id: "airpods", name: "AirPods Pro", isDefault: false, bluetooth: true, builtIn: false },
  { id: "usb", name: "USB microphone", isDefault: false, bluetooth: false, builtIn: false },
];

/** The same defaults as `Settings::default()` in Rust. */
export function settings(platform: Platform): Settings {
  const mac = platform === "macos";
  return {
    onboardingDone: true,
    general: { launchAtLogin: false, showStats: true, typingWpm: 40, checkForUpdates: true },
    appearance: { theme: "system", font: "commissioner", textScale: 1, motion: "system" },
    shortcuts: {
      dictate: mac ? "Alt+Space" : "Ctrl+Shift+Space",
      editSelection: mac ? "Alt+Shift+Space" : "Ctrl+Alt+Space",
      pasteLast: mac ? "Cmd+Ctrl+V" : "Ctrl+Alt+V",
      quickNote: "",
      cancel: "Escape",
    },
    capture: {
      microphone: null,
      avoidBluetooth: true,
      stopAfterSilenceSecs: 0,
      pauseWritesAfterMs: 1200,
      sounds: true,
      soundVolume: 0.5,
      muteOthers: false,
    },
    speech: {
      place: "device",
      localModel: "parakeet-tdt-0.6b-v3",
      cloudProvider: "groq",
      cloudModel: "",
      languages: [],
      liveWords: true,
      keepReadyMinutes: 5,
    },
    writing: { provider: null, model: "", baseUrl: "", instructions: "" },
    output: { method: "paste", restoreClipboard: true, trailingSpace: true, spokenCommands: true },
    pill: { show: "always", anchor: "bottom" },
    privacy: { history: "forever", audio: "days7", privateApps: [], privateMode: false },
    notes: { markdownFolder: null },
  };
}

/** Words per day this year, up to today, with a run of days in June as the longest. */
export function pastDays(now = Date.now()): { date: string; words: number }[] {
  const next = random(2026);
  const out: { date: string; words: number }[] = [];
  const today = new Date(now);
  for (let day = new Date(today.getFullYear(), 0, 1); day < today; day.setDate(day.getDate() + 1)) {
    const ago = Math.round((new Date(now).setHours(12, 0, 0, 0) - new Date(day).setHours(12, 0, 0, 0)) / DAY);
    const month = day.getMonth();
    const weekend = day.getDay() % 6 === 0;
    const usual = Math.round(
      (180 + next() * next() * 2600) * (0.35 + 0.65 * Math.min(1, (month + 1.5) / 9)) * (weekend ? 0.4 : 1),
    );
    let count = next() < (weekend ? 0.72 : 0.14) ? 0 : usual;
    const run = (month === 5 && day.getDate() > 3 && day.getDate() < 25) || (ago > 0 && ago < 19);
    if (run) count ||= 260 + Math.round(next() * 500);
    if (ago === 19 || (month === 5 && (day.getDate() === 3 || day.getDate() === 25))) count = 0;
    const date = `${day.getFullYear()}-${String(month + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}`;
    if (ago > 0) out.push({ date, words: count });
  }
  return out;
}

export const providerModels = ["openai/gpt-oss-20b", "openai/gpt-oss-120b", "llama-3.3-70b-versatile"];

/** The sentence the Styles page shows, at each strength. The numbers link to nothing here. */
const SAMPLE: Record<Style["strength"], Token[]> = {
  off: [
    "um hi priya so i looked at the the numbers and we're like twelve percent over can you ask daniel no sorry ilya to send the june invoice",
  ],
  light: [
    ["um", "", 1],
    ["hi", "Hi", 1],
    ["priya", "Priya,", 1],
    ["so", "", 1],
    ["i", "I", 1],
    "looked at",
    ["the", "", 1],
    "the numbers and we're",
    ["like", "", 1],
    "twelve percent",
    ["over", "over.", 1],
    ["can", "Can", 1],
    "you ask",
    ["daniel", "Daniel,", 1],
    "no",
    ["sorry", "sorry,", 1],
    ["ilya", "Ilya", 1],
    "to send the",
    ["june", "June", 1],
    ["invoice", "invoice?", 1],
  ],
  medium: [
    ["um", "", 1],
    ["hi", "Hi", 1],
    ["priya", "Priya,", 1],
    ["so", "", 1],
    ["i", "I", 1],
    "looked at",
    ["the", "", 1],
    "the numbers and we're",
    ["like twelve percent", "12%", 1],
    ["over", "over.", 1],
    ["can", "Can", 1],
    "you ask",
    ["daniel no sorry", "", 1],
    ["ilya", "Ilya", 1],
    "to send the",
    ["june", "June", 1],
    ["invoice", "invoice?", 1],
  ],
  strong: [
    ["um", "", 1],
    ["hi", "Hi", 1],
    ["priya", "Priya,", 1],
    ["so i looked at the the numbers and", "", 1],
    "we're",
    ["like twelve percent", "12%", 1],
    "over",
    ["", "budget.", 1],
    ["can you ask daniel no sorry", "Could", 1],
    ["ilya", "Ilya", 1],
    ["to", "", 1],
    "send the",
    ["june", "June", 1],
    ["invoice", "invoice?", 1],
  ],
};

/** Knows one sentence well and gives every other a light tidy. */
export function preview(style: Style, said: string, writingModel: boolean) {
  const strength = writingModel || style.strength === "off" ? style.strength : "light";
  const known = said === tidied(SAMPLE.off, []).raw;
  const result = known ? tidied(SAMPLE[strength], []) : fromText(said, "um");
  const marks = result.marks.map((mark) => ({
    ...mark,
    text: style.lowerCase && mark.kind !== "removed" ? mark.text.toLowerCase() : mark.text,
  }));
  const last = marks.at(-1);
  if (style.dropFinalStop && last) last.text = last.text.replace(/\.$/, "");
  return {
    marks,
    text: marks
      .filter((mark) => mark.kind !== "removed")
      .map((mark) => mark.text)
      .join(""),
  };
}
