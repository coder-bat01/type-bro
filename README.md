# keybr.rs

Minimal, production-ready Rust reimplementation of [keybr.com](https://github.com/aradzie/keybr.com) focused on **Practice**, **Typing Test**, and **Profile** analytics.

## Architecture

- **`crates/keybr-core`**: Pure Rust typing & adaptive learning engine (binary Markov phonetic model parser, guided letter unlocking & EMA per-key confidence, `TextInput` state machine, typing test sessions & distributions, profile summary/daily/streak statistics). Compiles to both native and `wasm32`.
- **`crates/keybr-wasm`**: `wasm-bindgen` wrapper exposing `WasmPracticeEngine` and `WasmTypingTest` for zero-latency client-side typing in the browser.
- **`crates/keybr-server`**: Production `axum` + SQLite (`rusqlite`, WAL mode) server with gzip compression, anonymous cookie-backed local profiles (`keybr_pid`), REST API, and SPA static serving.
- **`web/`**: Vanilla HTML/CSS/JS frontend with SVG virtual keyboard, SVG analytics charts, and Web Audio feedback.

## Build & Run

```powershell
# 1. Build the WASM package into web/pkg
wasm-pack build crates/keybr-wasm --target web --out-dir ../../web/pkg --release

# 2. Run all tests
cargo test --workspace

# 3. Build and start the production server
cargo run --release -p keybr-server
```

Environment variables (optional):
- `HOST` (default `127.0.0.1`)
- `PORT` (default `3000`)
- `DB_PATH` (default `keybr.db`)
- `WEB_DIR` (default `web`)
