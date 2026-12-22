# Crateseek — agent guide

Open source desktop Soulseek client in Rust and Svelte, inspired by Nicotine+.
License: GPL-3.0-or-later. Code, comments, commits and docs are in English.

## Stack

Tauri 2, Svelte 5 (runes), TypeScript strict, Vite. Tokio, sqlx + SQLite with
migrations, reqwest (rustls), serde, tracing, thiserror (libs), anyhow (app),
symphonia, rodio, keyring. Rust edition 2024, MSRV 1.94
(raised from 1.85 by the sqlx 0.9 / libsqlite3-sys security update).

## Layout

- `crates/protocol`: wire codec and messages. No I/O beyond async streams.
- `crates/core`: session, peers, searches, transfers, shares, library, scoring, DB.
- `crates/metadata`: providers, cache, news, follows.
- `crates/audio`: decoding, playback, tags, BPM, key.
- `crates/mockslsk`: test server and peer.
- `src-tauri`: thin commands and events only, no business logic.
- `ui`: Svelte. Talks to Rust only through `ui/src/lib/ipc.ts`.

`protocol`, `core`, `metadata`, `audio` never depend on Tauri.

## Commands

- Full gate: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && cargo deny check && npm run check && npm test && npm run build`
- Dev app: `npm run tauri dev`
- Rust checks: `cargo test -p <crate>`, `cargo clippy -p <crate> --all-targets -- -D warnings`
- UI checks: `npm run check`, `npm test`, `npm run build`
- Type bindings: `cargo test -p crateseek` regenerates `ui/src/lib/bindings/`.

## Conventions

- No `unwrap`/`expect` on runtime paths; bounded channels; every network call has a timeout.
- Commands return `Result<T, AppError { code, message }>`; TS types come from Rust via ts-rs.
- High-rate data is pushed in batches, at most 10 events per second.
- Peer data is hostile: cap sizes, validate lengths, sanitize filenames, serve only indexed shares.
- Strict CSP; minimal Tauri capabilities; no remote webview content except the Rust image cache.
- Never log passwords, personal data, absolute paths or secrets. No telemetry.
- Files under 400 lines; edit rather than rewrite. No comments unless needed.
- Spec silent: simplest option, log one line in `docs/DECISIONS.md`.
- Spec contradicted by real docs: follow real docs and log it.

## Agent workflow

- The main agent only plans, delegates, reviews and commits. It does not implement.
- Every implementation or test task goes to a `general` subagent; code search goes to `explore`.
- One task per subagent, with: goal, files, acceptance criteria, test command.
- Subagents return max 10 lines: files changed, test result, blockers. No code, no logs.
- Run subagents sequentially unless their files are disjoint.
