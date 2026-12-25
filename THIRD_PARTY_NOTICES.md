# Third-party notices

Talx is MIT licensed. It stands on the work below. Thank you.

## Code adapted into Talx

Parts of the paste, permission and audio code are adapted from these projects. Each adapted file says so at the top.

- [Handy](https://github.com/cjpais/Handy), MIT, Copyright (c) 2025 CJ Pais
- [handy-recorder](https://github.com/handy-computer/handy-recorder), MIT, Copyright (c) 2026 handy-computer

## Speech engine

[transcribe.cpp](https://crates.io/crates/transcribe-cpp), MIT, Copyright (c) 2026 The transcribe.cpp authors, is compiled into Talx. It contains the following.

### ggml

The tensor library underlying transcribe.cpp. Vendored under `ggml/`.

```
MIT License

Copyright (c) 2023-2026 The ggml authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

### miniz

A single-file deflate/inflate (zlib-subset) codec. transcribe.cpp uses it only
for Whisper's temperature-fallback compression-ratio heuristic; it replaces the
previous system-zlib dependency. Vendored under `src/third_party/miniz/`.

miniz is MIT-licensed. (The comment block at the top of the amalgamated
`miniz.c` / `miniz.h` still reads "public domain" — a stale artifact from the
project's pre-relicensing history; upstream's current and authoritative license
is the MIT text below, also shipped at `src/third_party/miniz/LICENSE`.)

```
Copyright 2013-2014 RAD Game Tools and Valve Software
Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC

All Rights Reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

---

### Silero VAD

The offline segmentation in `src/transcribe-vad.cpp` is
translated from `silero_vad/utils_vad.py`, pinned to silero-vad 6.2.3. The
authoritative text is `src/third_party/silero_vad/LICENSE`; native artifacts
include it as `LICENSE.silero_vad`.

```
MIT License

Copyright (c) 2020-present Silero Team

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Voice models

The Silero speech detector is inside the installer (MIT, Copyright (c) 2020-present Silero Team). The other models are not part of Talx. Talx downloads the one you choose from Hugging Face, where each has its own terms.

| Model | Made by | Licence |
|---|---|---|
| Parakeet TDT 0.6B v2 and v3 | NVIDIA | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), converted to GGUF |
| Nemotron 3.5 ASR Streaming 0.6B | NVIDIA | OpenMDW 1.1, converted to GGUF |
| Whisper | OpenAI | Apache 2.0 or MIT, as given on each model page, converted to GGUF |
| Cohere Transcribe 2.0 | Cohere | Apache 2.0, converted to GGUF |
| Qwen3 ASR | Alibaba Cloud | Apache 2.0, converted to GGUF |

## Fonts and icons

- [Commissioner](https://github.com/kosbarts/Commissioner), Copyright 2019 The Commissioner Project Authors, SIL Open Font License 1.1
- [Atkinson Hyperlegible Next](https://github.com/googlefonts/atkinson-hyperlegible-next), Copyright 2020-2024 The Atkinson Hyperlegible Next Project Authors, SIL Open Font License 1.1
- [Lucide](https://lucide.dev), ISC License, Copyright (c) Lucide Contributors

The full font licence is in `node_modules/@fontsource-variable/*/LICENSE` after `pnpm install`, and at <https://openfontlicense.org>.

## Libraries

The Rust crates are listed with exact versions in `Cargo.lock`, the JavaScript packages in `pnpm-lock.yaml`. To print their licences:

```bash
cargo install cargo-license && cargo license
pnpm licenses list --prod
```

The main ones are Tauri (MIT or Apache 2.0), React (MIT), TipTap (MIT), Radix UI (MIT), TanStack Query (MIT), rusqlite (MIT) and SQLite (public domain), cpal (Apache 2.0), rubato (MIT), reqwest (MIT or Apache 2.0) and keyring (MIT or Apache 2.0).

## MIT License text

This text applies to every item above marked MIT.

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
