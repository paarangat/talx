<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="" width="96" />
</p>

<h1 align="center">Talx</h1>

<p align="center">
  Hold a key, talk, and clean text appears where your cursor is.<br />
  Free, open source, and private: your voice stays on your computer.
</p>

<p align="center">
  <a href="https://github.com/paarangat/talx/releases/latest">Download</a> &middot;
  <a href="#what-it-does">What it does</a> &middot;
  <a href="#talx-and-wispr-flow">Talx and Wispr Flow</a> &middot;
  <a href="#build-it-yourself">Build it yourself</a> &middot;
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/images/home-dark.png" />
    <img src=".github/images/home-light.png" alt="The Talx window. Each dictation in the list has a small drawing of the voice that spoke it." width="900" />
  </picture>
</p>

## Get started

1. [Download Talx](https://github.com/paarangat/talx/releases/latest) for macOS, Windows or Linux.
2. Open it. Setup asks for the microphone, downloads a voice model (about 490 MB) and lets you try your first sentence.
3. Hold the shortcut in any app and talk. Let go, and the text is written.

There is no account, no word limit and no subscription.

Talx has no paid certificate, so your computer warns you the first time you open it. On a Mac, go to System Settings, Privacy & Security and choose *Open Anyway*. On Windows, choose *More info* and then *Run anyway*.

## What it does

**It keeps what you say.** Sound is saved to disk while you talk. If the app crashes, the network drops or the text has nowhere to go, the recording is on Home, ready to try again.

**It shows what it changed.** Talx takes out "um" and repeated words, and adds punctuation. Every change is marked in the text with a reason. Put any of them back with one click, or turn cleanup off and get exactly what you said.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/images/changes-dark.png" />
    <img src=".github/images/changes-light.png" alt="One dictation with its changes marked: removed words are struck through, and each mark says why." width="900" />
  </picture>
</p>

**It works offline.** The voice model runs on your computer. Parakeet covers English and 24 other European languages. Nemotron adds Hindi and more, and Whisper covers about 100 languages.

**It takes notes.** Talk into a note, or type. Notes are plain Markdown that you can export at any time.

**It learns your words.** Correct a name in a dictation and Talx offers to remember it. Snippets turn a short phrase into a longer text. Styles decide how much is tidied up in mail, chat and code.

**It works for more people.** Everything can be done from the keyboard and with a screen reader. You choose the text size, a font made for low vision, how long a pause may be, and whether you hold the key or press it once.

**Your voice has a shape.** Each dictation is drawn from your real voice levels. A page of them is a quiet record of what you said. There are no points and no leaderboards.

## Bring your own model, if you like

Everything above works without a key. A writing model adds three things:

- It follows you when you change your mind: "at four, no, at five" becomes "at five".
- It changes text by voice. Select some text, hold a second shortcut and say what you want: "make this shorter", "translate to German".
- It tidies up and sums up notes, and finds the to-dos in them.

It can run on your own computer, through Ollama, LM Studio or any server that speaks the OpenAI format. Or add your own key for an online service, for writing or for voice. The key is kept in the system keychain, and Talx talks to that service directly.

## Talx and Wispr Flow

Wispr Flow is good, and Talx owes it a lot. This is where they differ. The Wispr facts are from its own [pricing page](https://wisprflow.ai/pricing) and [help centre](https://docs.wisprflow.ai), read on 24 December 2026.

| | Talx | Wispr Flow |
|---|---|---|
| Price | Free | Free with a weekly limit, or $15 a month |
| Words per week | No limit | 5,000 on desktop before you pay |
| Account | None | Required |
| Works offline | Yes | No |
| Where your voice goes | Nowhere, unless you add a provider | Wispr's servers |
| Longest dictation | No fixed limit | 20 minutes on desktop |
| See and undo each change | Yes, one by one | Undo for the whole edit |
| Source code | Open, MIT | Closed |
| Phones | Not yet | iPhone and Android |
| Meeting notes and team features | No | Yes |

## Privacy

- Audio, text, notes and settings are files on your computer. You decide how long audio is kept, down to not at all.
- Talx collects no usage data.
- The network is used to download the model you pick, to check for updates (you can turn this off), and to reach a provider you set up yourself.

## Build it yourself

You need [Rust](https://rustup.rs), [Node.js 24](https://nodejs.org), [pnpm](https://pnpm.io) and the [Tauri system packages](https://v2.tauri.app/start/prerequisites/). CMake and a C++ compiler are needed for the speech engine.

```bash
git clone https://github.com/paarangat/talx.git
cd talx
pnpm install
pnpm tauri dev
```

To work on the interface only, run `pnpm dev` and open the address it prints. It uses made-up data and needs no Rust.

[ARCHITECTURE.md](ARCHITECTURE.md) explains how the parts fit together. [CONTRIBUTING.md](CONTRIBUTING.md) lists the checks to run before a pull request.

## Licence

[MIT](LICENSE). Talx stands on the work of others, above all [Handy](https://github.com/cjpais/Handy) and [transcribe.cpp](https://crates.io/crates/transcribe-cpp). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
