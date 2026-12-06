# Tapslate for Windows

Translate anything on your screen, in place. Press a shortcut, drag a rectangle, and Tapslate reads the text in
that region with on-device OCR, translates it with an LLM that sees the whole region for context, and draws the
translation right over the original — same position, colours and type size. Hold the mouse to peek at the
original; press Esc to close.

Windows companion of [Tapslate for Android](https://github.com/18230/tapslate-android). The macOS version lives in
its own repository.

## Features

- Tray app with a global shortcut (default **Alt+Q**). Left-click the tray icon, or launch Tapslate again from the
  Start menu / desktop shortcut, to open Settings; right-click for the menu. Closing Settings keeps Tapslate in the tray.
- Frozen, dimmed full-screen selection on every monitor at native resolution (per-monitor DPI aware)
- On-device OCR: PaddleOCR PP-OCRv6 small detection + recognition (Chinese, Japanese, English, Latin scripts) plus
  PP-OCRv5 script recognisers for Korean, Cyrillic, Thai, Arabic and Devanagari — nothing but the recognised text
  leaves your machine (Arabic/Thai/Devanagari regions send a small greyscale strip image to the model instead)
- One context-aware LLM request per region (any OpenAI-compatible chat-completions endpoint)
- In-place rendering: background and ink colour sampled from the screenshot, one size per text style,
  shrink-to-fit, right-to-left sources reflowed for left-to-right targets
- Low memory: one shared ONNX Runtime session per model (no CPU arena), script models load on demand, all models
  are dropped after 60 s idle and the heap / working set is trimmed, so the idle tray app uses a few MB
- Optional launch at login (Settings); a clear notice in Settings when the screen can't be captured
  (UAC / secure desktop, lock screen, protected video)
- 35 target languages; UI in English and 简体中文 (i18n table for more)

## Stack

Tauri 2 · Rust · ONNX Runtime (`ort`) · cosmic-text · xcap · WebView2

```
crates/tapslate-core   OCR (ocr.rs, engine.rs), paragraph grouping (layout.rs), LLM client (llm.rs),
                       renderer (render.rs, text.rs), pipeline.rs
crates/tapslate-cli    headless harness: PNG + rect in, rendered PNG out, timings, memory hold (--hold N)
src-tauri              the app (package tapslate-windows): tray, shortcut, capture, overlay windows, settings
ui                     overlay / result / settings pages (plain HTML + JS, no bundler)
models/ocr             ONNX models and dictionaries (~73 MB)
```

## Build

Requirements: Windows 10/11 x64, Rust (stable, MSVC toolchain), Visual Studio Build Tools, the WebView2 runtime
and the Tauri CLI (`cargo install tauri-cli --version "^2"`). ONNX Runtime binaries are downloaded by `ort` at
build time.

```powershell
cargo tauri dev            # run the app
cargo tauri build          # target\release\bundle\nsis\Tapslate_<ver>_x64-setup.exe and bundle\msi\*.msi
cargo run --release -p tapslate-cli -- in.png out.png --rect 0,0,800,600 --lang zh-Hans --llm llm.properties
```

The NSIS installer installs per user (no admin prompt) and adds Start-menu and desktop shortcuts. The installer is
not code-signed, so SmartScreen may warn on first run ("More info" → "Run anyway").

## Configuration

Settings (target language, LLM base URL, model and API key, shortcut, UI language, launch at login) are stored in
`%APPDATA%\com.tapslate.desktop\settings.json`. No endpoint or key is built into release builds.

For development, the `dev-llm` cargo feature pre-fills empty settings from `%USERPROFILE%\.screentranslator\llm.properties`
(`baseUrl=`, `apiKey=`, `model=`) at build time; never enable it for release builds.

## License

© 2026 Tapslate. All rights reserved. The bundled PaddleOCR models are © PaddlePaddle Authors, Apache-2.0.
