# Foundations (apply to all phases)

## Stack
Tauri 2, Svelte 5 (runes), TypeScript strict, Vite. Tokio, sqlx + SQLite with migrations,
reqwest (rustls), serde, tracing, thiserror (libs), anyhow (app), symphonia, rodio, keyring.
Check the current stable version of each before pinning. Commit lockfiles.

## Layout and dependency rules
- `crates/protocol`: wire codec and messages. No I/O beyond async streams.
- `crates/core`: session, peers, searches, transfers, shares, library, scoring, DB.
- `crates/metadata`: providers, cache, news, follows.
- `crates/audio`: decoding, playback, tags, BPM, key.
- `crates/mockslsk`: test server and peer.
- `src-tauri`: thin commands and events only. No business logic.
- `ui`: Svelte. Talks to Rust only through one typed `ui/src/lib/ipc.ts`.
`protocol`, `core`, `metadata`, `audio` never depend on Tauri.

## IPC
- Commands return `Result<T, AppError { code, message }>`. UI translates by `code`.
- Generate TS types from Rust (ts-rs or tauri-specta, pick the maintained one). No hand duplicates.
- High rate data (search results, progress) is pushed in batches, at most 10 events per second.

## Reliability
No `unwrap`/`expect` on runtime paths. Bounded channels. Every network call has a timeout.
Cancellation for searches, transfers and analysis. Reconnect with exponential backoff,
except after a "logged in elsewhere" disconnect.

## Security
Peer data is hostile: cap message and decompressed sizes, validate lengths before allocating,
sanitize remote filenames (separators, `..`, reserved Windows names, length), write only inside
download dirs, serve only indexed shared files. Strict CSP, minimal Tauri capabilities.
No remote content in the webview except through the Rust image cache. Never log passwords.

## Open source
GPL-3.0-or-later, credit Nicotine+. No personal data, absolute paths, secrets or telemetry.
Paths come from OS standard directories. README: users must respect copyright law.

## Gate
`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`,
`cargo deny check`, `npm run check`, `npm test`, `npm run build`.

## Reference
Clone Nicotine+ to `/tmp/nicotine-ref` (read only, never commit). Protocol: `doc/SLSKPROTOCOL.md`.
Grep it and read only the needed messages.
