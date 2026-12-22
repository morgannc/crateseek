# Architecture

Crateseek is a Tauri 2 desktop application: a Rust workspace owns all protocol,
storage, metadata, audio and background work, while a Svelte 5 frontend renders
UI and communicates only through typed IPC. The design keeps business crates
independent of Tauri so they can be tested headlessly.

## Crate layout and dependency direction

| Crate | Responsibility | Dependencies |
| --- | --- | --- |
| `crates/protocol` | Soulseek wire codec, framing, message types, bounded decompression; no I/O beyond async streams | `flate2`, `md-5`, `tokio`, `thiserror` |
| `crates/metadata` | Providers (Deezer, iTunes, MusicBrainz, Cover Art Archive, RSS/Atom), rate-limited HTTP, disk cache, genres, filename matching, news | `reqwest` (rustls), `roxmltree`, `sha2`, `unicode-normalization`, `tokio` |
| `crates/audio` | Tag/duration probing (symphonia), playback (rodio), BPM/key DSP (rustfft), preview cap | `symphonia`, `rodio`, `rustfft`, `serde` |
| `crates/core` | Engine, session, peers, searches, downloads/uploads, shares, SQLite, settings/keyring, playlists, wishlist, follows, scoring, analysis records | `crateseek-protocol`, `crateseek-metadata`, `crateseek-audio`, `sqlx`, `keyring`, `walkdir` |
| `crates/mockslsk` | In-process mock Soulseek server and peer for tests | `crateseek-protocol` |
| `src-tauri` | Thin Tauri commands, DTOs, event batching, app wiring, background task hosts | all app crates, `tauri`, `tauri-plugin-notification` |
| `ui` | Svelte 5 + TypeScript UI; no Rust/business logic | `@tauri-apps/api` |

Dependency direction is acyclic:

```
protocol   metadata   audio
    \         |       /
     \        |      /
        core
          |
      src-tauri  <---  ui (Tauri IPC only)
```

`mockslsk` depends only on `protocol`. `protocol`, `metadata`, `audio` and
`core` never depend on Tauri. `ui` has no direct network or filesystem access;
it calls `ui/src/lib/ipc.ts`, which wraps `invoke`/`listen` and imports
generated bindings.

## Runtime data flow

1. **UI → Rust commands.** Svelte views call typed functions in `ipc.ts`, which
   invoke Tauri commands (`bootstrap`, settings, search, transfers, browse,
   shares, news/covers/genres, playlists/wishlist/follows, player, analysis).
2. **Command layer.** Commands in `src-tauri/src` validate input, map errors to
   `AppError { code, message }` and lock `AppState` (`engine`, `player`,
   `metadata`, analysis cancellation flag). No protocol or persistence logic
   lives here.
3. **Engine.** `crateseek-core::Engine` owns the optional `Session` (server and
   peer connections), `TransferManager`, search state, share index, settings,
   follow manager and database. `next_event` selects between session events and
   transfer task events with a short timeout; `maybe_background_scan` runs from
   the same poll loop.
4. **Rust → UI events.** Engine events are converted to `BackendEvent`, sent on
   a bounded channel (256) and batched by a 100 ms tick that emits at most 10
   `crateseek://events` payloads per second as JSON arrays. High-rate search
   deltas and transfer progress therefore never flood the webview.
5. **Metadata.** `MetadataService` serves News, covers, genres, matching,
   provider BPM and previews through per-provider HTTP clients and a disk cache.
   The UI requests covers/previews via commands and receives validated bytes or
   data URLs, never remote image URLs.
6. **Audio.** `Player` handles local files and 30-second previews through a
   rodio backend (or a headless-safe backend in tests). `probe_audio` extracts
   tags; the analysis worker combines tags, provider BPM and local DSP.
7. **Persistence.** `Database` wraps a SQLite pool opened in the application
   data directory as `crateseek.db`; `sqlx::migrate!` applies migrations at
   startup. Metadata/cache files live under the application cache directory in
   `metadata/`.

## SQLite schema and migrations

| Migration | Tables | Purpose |
| --- | --- | --- |
| `0001_init.sql` | `settings`, `searches`, `transfers`, `shared_files` | Key/value settings JSON; search history metadata; download/upload rows with offset, state, error; indexed share files with tags |
| `0002_phase4.sql` | `playlists`, `playlist_items`, `wishlist`, `follows`, `releases`, `metadata_cache` | Playlist ordering and local/download items; wishlist ownership; deduped follows and releases; core metadata cache entries |
| `0003_phase5.sql` | `track_analysis`, `track_files` | Hash-keyed BPM/key values with source/confidence; path → hash map for the analysis cache |

sqlx's `_sqlx_migrations` table tracks applied versions. Upgrade tests create
older schemas and apply later migrations. Search result rows and transient
session state stay in memory; only search history metadata is persisted.
Passwords are never stored in SQLite; they live in the OS keyring (service
`crateseek`) with a session-memory fallback when the keyring is unavailable.
Theme (`crateseek.theme`) and locale (`crateseek.locale`) are UI preferences in
localStorage.

## Security boundaries

- **Hostile peers and servers.** `crates/protocol` caps frames at 8 MiB,
  decompressed payloads at 64 MiB, strings at 1 MiB, byte fields at 8 MiB and
  collections at 1M items. Unknown declarations are rejected or ignored per
  phase decisions; malformed/truncated input is an error, not a panic. Every
  network path uses timeouts.
- **Share and download paths.** Share roots map to virtual paths
  `<root-name>\<relative path>` with backslashes. Only indexed paths are served;
  requests that are absolute or contain drive letters, NUL, `.`/`..` or empty
  components are rejected. Download filenames are sanitized before joining the
  download directory, and partial downloads use a `.part` suffix.
- **Webview and CSP.** `send_default` CSP allows only self scripts/styles, IPC
  connections and local/data images; the dev CSP is separate. The default
  capability applies to the `main` window with only `core:default` and
  `notification:default`. No remote webview content is loaded.
- **Rust media cache.** Covers are fetched in Rust, capped at 8 MiB, validated
  by magic bytes (JPEG/PNG/WEBP), cached for 30 days and returned as data URLs.
  Preview URLs must be HTTPS on provider allowlisted hosts
  (`dzcdn.net`, `audio-ssl.itunes.apple.com`, `mzstatic.com`), are capped at
  2 MiB and cached/decoded in Rust with a 30-second playback cap.
- **External links.** `open_external` accepts only HTTPS URLs without
  credentials, whitespace or control characters, up to 2048 characters, and
  opens them detached in the system browser.
- **Credentials and logs.** Passwords stay in the keyring or session memory and
  are not logged or exported. Logging and any diagnostic log export must omit
  passwords, tokens, secrets, absolute personal paths and private content.
  There is no telemetry.
- **Dependencies.** `deny.toml` enforces allowed licenses (GPL-3.0-or-later,
  permissive licenses; no AGPL), advisory checking, wildcard bans and
  crates.io-only sources via `cargo deny check`.

## Concurrency and background tasks

| Task | Trigger/timing | Notes |
| --- | --- | --- |
| Tauri command handlers | On UI invoke | Async; lock engine/player mutexes briefly; input validation and error mapping |
| Engine poll loop | Continuous; `next_event` waits up to 100 ms | Polls session events, transfer task events and due background share scans |
| Event batcher | 100 ms tick | Coalesces events into at most 10 emissions per second on `crateseek://events` |
| Share scan | At startup and every 5 minutes (300 s) when share folders exist | Incremental by path/size/mtime; probes tags/duration/bitrate only for new/changed files; updates in-memory share index |
| Follow checks | At launch and every 12 hours | Checks due follows, marks unseen releases new, emits events and OS notifications; first check imports back catalogue silently |
| Analysis worker | Single sequential worker spawned at startup; polls every 500 ms | Tries provider BPM with 3 s timeout, then local DSP with cancellation checks; yields 100 ms between files; first 90 s of audio; cooperatively low priority (no OS nice level) |
| Metadata HTTP | Per request | 10 s timeout, 8 MiB response cap, per-provider rate limits (Deezer/MusicBrainz/Cover Art/feeds 1 req/s, iTunes 3 s) |
| Disk cache | Metadata/covers 30 days; news 6 hours | Stale cache fallback keeps News/genres usable offline |
| Player | On demand | Rodio playback with queue/seek/volume; previews capped at 30 s; headless backends return errors without crashing |

All channels are bounded. Cancellation (search stop, transfer cancel, analysis
cancel) is explicit through tokens or atomic flags.

## Errors, types and i18n

- Library crates use `thiserror` error enums (`ProtocolError`, `CoreError`,
  `MetadataError`, `AudioError`). Tauri commands map them to
  `AppError { code, message }` with stable codes such as `INVALID_INPUT`,
  `NETWORK`, `TIMEOUT`, `LOGIN_REJECTED`, `AUDIO`, `LOG_EXPORT` and
  `OPEN_EXTERNAL`; UI maps known codes to localized generic messages
  (`ui/src/lib/errors.ts`) rather than showing raw backend text.
- DTOs derive `ts-rs::TS` and export to `ui/src/lib/bindings/` when tests run
  (`cargo test -p crateseek` documents the binding step). Generated files are
  committed so the UI builds before Rust tests. `ipc.ts` is the only UI module
  that imports bindings and calls Tauri.
- UI text uses reactive dictionaries in `ui/src/lib/i18n*.ts`; English and
  French keys are kept in sync by tests. Locale and theme are stored in
  localStorage. Errors surface as localizable banners while preserving stable
  error codes for diagnostics.
- Components keep loading, empty and error states; keyboard focus, context
  menus, reduced-motion handling and virtualized tables are implemented in the
  Svelte layer without altering the Rust boundary.
