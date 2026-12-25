# Contributing to Talx

Thank you for helping. Small fixes can go straight to a pull request. For anything that changes how Talx behaves or looks, open an issue first so nobody builds the wrong thing.

## Get it running

You need Node 24, pnpm 12, Rust (stable), CMake and a C++ compiler.

- **macOS**: `xcode-select --install`, `brew install cmake`
- **Windows**: Visual Studio Build Tools with C++, and CMake
- **Ubuntu/Debian**: the package list is in [`.github/actions/setup/action.yml`](.github/actions/setup/action.yml)

```bash
pnpm install
pnpm tauri dev     # the app
pnpm dev           # only the interface, in a browser, with example data
```

The browser version is the quickest way to work on the interface. Add `?theme=dark`, `?platform=windows`, `?empty` or `?onboarding` to the address, or open `/pill.html?state=listening`.

## Before you open a pull request

```bash
pnpm lint && pnpm build && pnpm test
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

If you change `crates/talx-core/src/types.rs`, `cargo test -p talx-core export_bindings` writes the TypeScript side.

## How things are done here

- Read [ARCHITECTURE.md](ARCHITECTURE.md) once. It is short.
- **Never lose words, never change them silently, never send anything the person did not choose to send.** A change that breaks one of these is not merged, however useful it is.
- Never log what somebody said, a key, the clipboard or a window title.
- Text in the app is plain and short. Say what happened and what to do. No jargon.
- Everything works with the keyboard and a screen reader. The tests check part of it; you check the rest.
- Talx is MIT licensed. Please do not bring in code from GPL or AGPL projects, even a few lines. Code from MIT projects is fine with a note in the file and in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
- Pasting and permissions can only be judged on a real computer. If you touch them, go through the checklist for your system in `docs-dev/` and say so in the pull request.
