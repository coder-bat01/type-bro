<div align="center">

<img src="web/assets/logo.svg" alt="type_bro logo" width="60" height="60" />

# type bro

**A minimal, fast touch-typing practice app built with Rust, WebAssembly, and SQLite.**

Focused solely on **Practice**, **Typing Test**, and **Profile** analytics — inspired by [keybr.com](https://github.com/aradzie/keybr.com).

[![Rust](https://img.shields.io/badge/Rust-stable-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![WebAssembly](https://img.shields.io/badge/WebAssembly-wasm--pack-654FF0?logo=webassembly&logoColor=white)](https://rustwasm.github.io/wasm-pack/)
[![Axum](https://img.shields.io/badge/Backend-Axum%200.8-2b3137)](https://github.com/tokio-rs/axum)
[![SQLite](https://img.shields.io/badge/Database-SQLite-003B57?logo=sqlite&logoColor=white)](https://www.sqlite.org/)
[![Live Demo](https://img.shields.io/badge/Demo-type--bro--typing.web.app-FFCA28?logo=firebase&logoColor=black)](https://type-bro-typing.web.app)
[![License: AGPL v3](https://img.shields.io/badge/License-AGPL--3.0-blue.svg)](./LICENSE)

[Live Demo](https://type-bro-typing.web.app) · [Features](#features) · [Quick Start](#quick-start) · [Controls](#controls--shortcuts) · [Architecture](#architecture) · [API](#api-reference) · [Privacy](#persistence--privacy)

<br />

<img src="docs/screenshot.png" alt="type bro — adaptive touch-typing practice view" width="920" />

</div>

## Features

### Adaptive Practice
- **Progressive key unlocking** — starts with the 6 most frequent letters and unlocks the next key once every active key meets your target speed (WPM or CPM).
- **Hybrid word generation** — blends real English words matching your active key set with phonetic Markov pseudo-words (`assets/model-en.data`).
- **Per-key analytics** — exponential moving average (`alpha = 0.1`) speed tracking and learning-rate estimation.
- **Multiple layouts** — US QWERTY, UK QWERTY, Colemak, and Dvorak, plus optional home-row-first ordering, weak-key recovery, capitals, and punctuation.
- **Visual keyboard guide** — live SVG keyboard with muted finger-zone colors, next-key indicator, and a finger-aligned home-row hand placement overlay (`web/assets/hands-placement.svg`).

### Typing Test
- **Scrolling 5 × 55 layout** supporting Common English Words (top 100 / 250 / 500 / 1000), Phonetic Pseudo-words, and *Alice in Wonderland*.
- **Flexible durations** — timed (`15s`, `30s`, `60s`) or character-count (`100`, `500`, `1000`) runs.
- **Post-test report** — speed, accuracy, percentile comparison, rolling speed curve, and keystroke latency histogram.

### Profile & Analytics
- All-time and daily summaries with daily goal progress tracking.
- Per-key speed vs. target bar chart, smoothed speed/accuracy trends, keyboard heatmap, and 26-week activity calendar.
- JSON export/import and one-click local progress reset.

### Minimal Interface
- **Low-glare themes** — Charcoal (default), Warm Cocoa, Deep Slate, and Warm Paper (light).
- **Typography & customization** — bundled offline `Ubuntu Mono` default font (plus Roboto Mono, JetBrains Mono, IBM Plex Mono, Nunito, and Inter), caret shapes (`underline`, `block`, `box`, `bar`), and configurable whitespace markers.
- **Free-form workspace** — collapsible right sidebar, Full and Compact layout modes, press-and-drag repositioning with background overlap blur, corner resize handles, and hold/`Ctrl`/`Alt` + scroll zoom.

## Quick Start

### Prerequisites

- [Rust](https://rustup.rs/) (`stable`)
- The `wasm32-unknown-unknown` compilation target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```
- [`wasm-pack`](https://rustwasm.github.io/wasm-pack/installer/)

### Build & Run

```bash
# 1. Build the WebAssembly core
wasm-pack build crates/keybr-wasm --target web --out-dir ../../web/pkg --release

# 2. Run unit tests
cargo test -p keybr-core -p keybr-server

# 3. Build and start the server
cargo run --release -p keybr-server
```

Open [http://127.0.0.1:3000](http://127.0.0.1:3000) in your browser.

### Environment Variables

| Variable  | Default     | Description                         |
| --------- | ----------- | ----------------------------------- |
| `HOST`    | `127.0.0.1` | Server bind address                 |
| `PORT`    | `3000`      | Server listening port               |
| `DB_PATH` | `keybr.db`  | SQLite database file path           |
| `WEB_DIR` | `web`       | Directory serving frontend assets   |

### Deploy to Firebase Hosting (Static WASM Mode)

When served without `keybr-server`, the app automatically detects that `/api/bootstrap` is unavailable and runs **Practice**, **Typing Test**, and **Profile** analytics completely in WebAssembly with `localStorage` persistence.

```bash
wasm-pack build crates/keybr-wasm --target web --out-dir ../../web/pkg --release
npx firebase-tools deploy --only hosting
```

## Controls & Shortcuts

| Action                              | Control                                                |
| ----------------------------------- | ------------------------------------------------------ |
| Activate typing box                 | Click or press `Enter`                                 |
| Reset current lesson or test        | `Esc` or `Ctrl+R` (Practice — preserves saved metrics) |
| Skip to next lesson                 | `Ctrl+Enter`                                           |
| Toggle layout mode (Full / Compact) | Layout icon in the top-right toolbar                   |
| Move typing box or keyboard         | Press and drag directly; release to stop               |
| Resize typing box or keyboard       | Drag the bottom-right corner, or hold/`Ctrl`/`Alt` + scroll |
| Close Help or Settings modal        | `Esc`                                                  |

## Architecture

```text
.
├── assets/               # Phonetic model, word list, book sample, speed/accuracy distributions
├── crates/
│   ├── keybr-core/       # Pure Rust typing, lesson, phonetic Markov, test, and analytics engine
│   ├── keybr-wasm/       # wasm-bindgen bindings exposing WasmPracticeEngine & WasmTypingTest
│   └── keybr-server/     # Axum HTTP server, SQLite (WAL mode), gzip, and SPA static serving
├── docs/
│   └── screenshot.png    # Application preview screenshot
└── web/                  # Vanilla HTML/CSS/JS frontend, SVG charts/keyboard, bundled Ubuntu Mono
```

- **Local zero-latency engine** — `keybr-core` compiles to WebAssembly (`web/pkg`) so every keystroke, lesson transition, and typing test update executes directly in the browser.
- **Lightweight server** — `keybr-server` serves static assets, handles SPA routes (`/practice`, `/typing-test`, `/profile`), and persists profiles, settings, and results in SQLite.

## API Reference

| Method   | Endpoint         | Description                                                      |
| -------- | ---------------- | ---------------------------------------------------------------- |
| `GET`    | `/api/health`    | Health check returning `{ "status": "ok" }`                      |
| `GET`    | `/api/bootstrap` | Ensures profile cookie and returns saved settings and results    |
| `PUT`    | `/api/settings`  | Persists settings JSON for the current profile                   |
| `GET`    | `/api/results`   | Lists completed results for the current profile                  |
| `POST`   | `/api/results`   | Validates and appends a completed `ResultRecord`                 |
| `DELETE` | `/api/results`   | Clears all results for the current profile                       |
| `POST`   | `/api/import`    | Bulk-imports validated JSON result records                       |
| `GET`    | `/api/profile`   | Returns aggregated profile stats, daily activity, and key scores |

## Persistence & Privacy

No account is required for local use. On the first visit, the server issues an anonymous `keybr_pid` cookie containing **only a random UUIDv4 identifier** (`HttpOnly; SameSite=Lax; Path=/; Max-Age=315360000`).

- Settings and typing history live in SQLite (`keybr.db`), keyed by `profile_id`.
- A backup copy is mirrored in browser `localStorage`, so clearing the cookie restores your local history on the next visit.
- For public HTTPS deployments, enable the `Secure` cookie flag and pair it with signed session tokens (or attach a `users` table to `profile_id`).

## Credits & License

Inspired by [aradzie/keybr.com](https://github.com/aradzie/keybr.com). Language assets (`model-en.data`, `words-en.json`, `book-en-alice.txt`, `dist_speed.json`, `dist_accuracy.json`), bundled `Ubuntu Mono` webfonts, and the hand-placement overlay (`web/assets/hands-placement.svg`) are adapted from the open-source `keybr.com` repository.

Licensed under the **GNU Affero General Public License v3.0** — see [LICENSE](./LICENSE).
