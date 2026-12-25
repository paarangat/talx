# How Talx is built

Talx is a Tauri 2 app: Rust does the work, React shows it. Three rules explain most decisions.

1. **Never lose what someone said.** Audio goes to disk while it is being recorded. Text ends on the clipboard when it cannot be written. A crash, a dead network or a missing permission may delay the words, never drop them.
2. **On this computer unless you say otherwise.** The first run downloads a speech model and nothing else. Every network call goes to a provider the user picked, with the user's own key.
3. **Change nothing silently.** Every change between the words heard and the text written is recorded with a reason, shown on request, and can be put back.

## The parts

| Path | What it does | May depend on |
|---|---|---|
| `crates/talx-core` | Types, SQLite store, cleanup rules, marks, prompts, the guard, stats. No I/O except the database. | nothing of ours |
| `crates/talx-engine` | Microphone, spooling, speech detection, local models (in a child process), cloud speech, writing models, API keys, sounds. | core |
| `crates/talx-platform` | Frontmost app, selected text, pasting, permissions, single-key triggers, muting. One folder per system. | core (types only) |
| `src-tauri` | Puts it together: the session, commands, windows, tray, shortcuts, updates, command line. | all three |
| `src` | The interface. Talks to the app only through `src/lib/ipc.ts`. | |

`talx-engine` and `talx-platform` do not know each other. Only the session in `src-tauri` knows both.

## One dictation, start to finish

```
shortcut ─▶ session ─▶ audio::Recorder ─▶ audio/<id>.wav         (disk, while you speak)
                │              └─▶ listen::Listener ─▶ live words  (cut at pauses, so stopping is quick)
                ▼
             finish ─▶ cleanup::clean ─▶ engine.write ─▶ guard::check ─▶ platform::insert
                          rules           optional       or keep rules     or clipboard
                                                                              │
                                                              store: text, marks, levels
```

The session owns one `SessionState` and sends it on every change. Windows draw that state; they never keep their own idea of what is going on.

Before the first sound the row is already in the database as `pending`. At launch, pending rows with audio are transcribed again and offered on Home.

## Types cross the bridge once

`crates/talx-core/src/types.rs` is the source. `cargo test -p talx-core export_bindings` writes `src/lib/bindings.ts`. Do not edit that file. Commands and events are listed in `src/lib/ipc.ts`; a test in `src-tauri` checks that both sides have the same names.

Commands fail with a `Problem`: a kind the interface can act on and a sentence a person can read.

## The interface without the app

`pnpm dev` in a browser runs the whole interface against `src/mock`, a small in-memory backend with believable data. Component tests, accessibility checks and screenshots use it too. `?theme=dark`, `?platform=windows`, `?empty`, `?onboarding` and `/pill.html?state=listening` pick a situation.

## The local engine is another process

`talx --engine-worker` is the same binary running only the speech engine. A crash in a model cannot take the app down, and its memory goes back to the system when it has been idle.

## Files on disk

```
<app data>/talx.db                 history, notes, dictionary, snippets, styles, settings
<app data>/audio/<dictation>.wav   kept as long as the privacy settings say
<app data>/models/                 downloaded models, checked against a pinned hash
```

API keys are in the Keychain, Credential Manager or Secret Service, never in the database.

## Words we use

*Dictation*: one press of the shortcut. *Print*: the drawing of a voice from its levels. *Marks*: the edit marks. *Voice model*: speech to words. *Writing model*: words to better words. The interface uses the same terms as this file, and never "transcription", "LLM", "inference" or "STT".
