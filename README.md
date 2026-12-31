# type bro

A minimal, fast touch-typing practice app built with **Rust** (`axum` + `wasm-pack` + SQLite) and a lightweight vanilla HTML/CSS/JS frontend. Inspired by [keybr.com](https://github.com/aradzie/keybr.com), focused solely on **Practice**, **Typing Test**, and **Profile** analytics.

<p align="center">
  <img src="docs/screenshot.png" alt="type bro practice view" width="900" />
</p>

## Screenshots

| Hand Placement Guide | Profile Analytics |
| --- | --- |
| ![Hand placement overlay](docs/screenshot-hands.png) | ![Profile analytics charts](docs/screenshot-profile.png) |

## Features

- **Adaptive Practice**
  - Starts with the 6 most frequent letters and unlocks new keys as every active key reaches your target speed (WPM or CPM).
  - Combines real English dictionary words matching your active letters with phonetic Markov pseudo-words (`model-en.data`).
  - Exponential moving average (EMA, `alpha = 0.1`) per-key speed tracking and learning-rate estimates.
  - Supports **US QWERTY**, **UK QWERTY**, **Colemak**, and **Dvorak** layouts, optional home-row-first ordering, weak-key recovery, capitals, and punctuation.
  - Live SVG virtual keyboard with muted finger-zone colors, next-key pointer ring, and a finger-aligned home-row hand placement overlay (`web/assets/hands-placement.svg`).
- **Typing Test**
  - Multi-line scrolling test (`5 × 55` layout) with **Common English Words** (top 100–1000), **Phonetic Pseudo-words**, or **Alice in Wonderland** text sources.
  - Timed (`15s`, `30s`, `60s`) or character-count (`100`, `500`, `1000`) durations.
  - Post-test report with speed, accuracy, percentile estimates, rolling speed chart, and keystroke latency histogram.
- **Profile & Analytics**
  - All-time and daily summaries, daily goal progress, per-key speed vs. target bar chart, smoothed speed/accuracy trend chart, keyboard confidence heatmap, and 26-week activity calendar.
  - Export/import JSON backups and one-click progress reset.
- **Minimal, Cozy UI**
  - Bundled `Ubuntu Mono` default typing font (works offline), plus selectable fonts, caret shapes (`underline`, `block`, `box`, `bar`), and whitespace markers.
  - Low-glare themes: **Charcoal** (default), **Warm Cocoa**, **Deep Slate**, and **Warm Paper (Light)**.
  - Collapsible right sidebar, **2 layout modes** (Full with keyboard / Compact without keyboard), direct press-and-drag repositioning with back-section overlap blur, bottom-right corner resize handles, and hold/Ctrl/Alt + scroll zoom.

## Architecture

```text
.
├── assets/               # Phonetic model, English word list, book sample, speed/accuracy distributions
├── crates/
│   ├── keybr-core/       # Pure Rust typing, lesson, phonetic Markov, test, and analytics engine
│   ├── keybr-wasm/       # wasm-bindgen bindings exposing WasmPracticeEngine & WasmTypingTest
│   └── keybr-server/     # Axum HTTP server + SQLite (WAL mode) + static SPA serving + gzip
└── web/                  # Vanilla HTML/CSS/JS frontend, SVG charts/keyboard, bundled Ubuntu Mono fonts
```

- **Zero-latency typing**: `keybr-core` compiles to WebAssembly (`web/pkg`) so every keystroke, adaptive lesson update, and typing test tick runs locally in the browser.
- **Lightweight backend**: `keybr-server` serves the static frontend, handles SPA fallback routes (`/practice`, `/typing-test`, `/profile`), and persists profiles, settings, and results in SQLite.

## Prerequisites

- [Rust](https://rustup.rs/) (`stable`)
- `wasm32-unknown-unknown` target:
  ```bash
  rustup target add wasm32-unknown-unknown
  ```
- [`wasm-pack`](https://rustwasm.github.io/wasm-pack/installer/)

## Build & Run

### 1. Build the WebAssembly package

```bash
wasm-pack build crates/keybr-wasm --target web --out-dir ../../web/pkg --release
```

### 2. Run tests

```bash
cargo test -p keybr-core -p keybr-server
```

### 3. Build and start the server

```bash
cargo run --release -p keybr-server
```

Then open `http://127.0.0.1:3000`.

### Environment Variables

| Variable  | Default     | Description                         |
| --------- | ----------- | ----------------------------------- |
| `HOST`    | `127.0.0.1` | Bind address                        |
| `PORT`    | `3000`      | Listen port                         |
| `DB_PATH` | `keybr.db`  | Path to the SQLite database file    |
| `WEB_DIR` | `web`       | Directory containing frontend files |

## Keyboard Shortcuts & Controls

| Action                              | Shortcut / Control                             |
| ----------------------------------- | ---------------------------------------------- |
| Activate typing box                 | Click or press `Enter`                         |
| Reset current lesson / test         | `Esc` or `Ctrl+R` (Practice) — keeps metrics   |
| Skip to next lesson                 | `Ctrl+Enter`                                   |
| Switch layout mode (Full / Compact) | Layout icon in top-right toolbar               |
| Move typing box or keyboard         | Press and drag directly; release to stop       |
| Resize typing box or keyboard       | Drag bottom-right corner, or hold/`Ctrl`/`Alt` + scroll |
| Close Help / Settings modal         | `Esc`                                          |

## API Overview

| Method   | Path             | Description                                               |
| -------- | ---------------- | --------------------------------------------------------- |
| `GET`    | `/api/health`    | Health check (`{ "status": "ok" }`)                       |
| `GET`    | `/api/bootstrap` | Ensures profile cookie and returns settings + results     |
| `PUT`    | `/api/settings`  | Saves settings JSON for the current profile               |
| `GET`    | `/api/results`   | Lists saved results for the current profile               |
| `POST`   | `/api/results`   | Validates and appends a completed `ResultRecord`          |
| `DELETE` | `/api/results`   | Clears all results for the current profile                |
| `POST`   | `/api/import`    | Bulk-imports validated JSON result records                |
| `GET`    | `/api/profile`   | Returns aggregated profile stats, daily activity, and key data |

## Local Persistence & Privacy

No login or signup is required yet. On your first visit, the server issues an anonymous `keybr_pid` cookie containing **only a random UUIDv4 profile ID** (`HttpOnly; SameSite=Lax; Path=/; Max-Age=315360000`).

- Actual settings and typing history are stored in SQLite (`keybr.db`) keyed by `profile_id`.
- A copy is mirrored in browser `localStorage` so clearing the cookie re-imports your local history on the next visit.
- If you later deploy publicly over HTTPS, add the `Secure` cookie flag and signed session tokens (or add a `users` table linked to `profile_id` for accounts/sign-up).

## Credits & License

Inspired by [aradzie/keybr.com](https://github.com/aradzie/keybr.com). Language assets (`model-en.data`, `words-en.json`, `book-en-alice.txt`, `dist_speed.json`, `dist_accuracy.json`), bundled `Ubuntu Mono` webfonts, and the hand-placement guide (`web/assets/hands-placement.svg`) are adapted from the open-source `keybr.com` repository.

Released under the **GNU Affero General Public License v3.0** — see [LICENSE](./LICENSE).
