# Progress

## Phase 0 — scaffold (done)
- [x] AGENTS.md, PROGRESS.md, DECISIONS.md
- [x] Cargo workspace, Tauri app, Svelte UI, deny.toml, .gitignore, .editorconfig, LICENSE
- [x] GitHub Actions gate (Linux, Windows, macOS)
- [x] ADR 001 protocol decision
- [x] Gate passes on empty app; `npm run tauri dev` under WSLg verified

## Phase 1 — protocol and mock (done)
- [x] Codec for server, peer init, peer, distributed and file messages needed by V1
- [x] Protocol constants (client version 177.1), default handling and obsolete-message behavior
- [x] Direct and indirect peer connections, configurable listen port (UPnP omitted)
- [x] Distributed network participation: parents, branch messages, embedded/distributed searches, answering from shares
- [x] `mockslsk`: login ok/fail, peer address, search fan-out, shares, transfer, queue, errors, delays
- [x] Round-trip tests per message plus proptest malformed/truncated/oversized input tests
- [x] Integration tests: login, search, get result via direct and indirect connections; distributed search response

## Phase 2 — search, transfers, shares, base UI (done)
- [x] Settings: account, keyring password with session fallback, port, folders, limits
- [x] Search: text, excluded words, format, min bitrate, size range, free slot; tabs, history, stop; configurable 5000-result cap
- [x] Downloads: queue, pause, resume from offset, retry, cancel, folder, restart recovery; states queued/connecting/transferring/paused/completed/failed
- [x] Shares: background incremental scan (path, size, mtime), tags/duration/bitrate indexed; answers search, browse, folder contents
- [x] Uploads: queue, slot count, speed limit, per-user block; traversal requests denied
- [x] Browse user shares, load folder contents, download file/folder
- [x] First-run wizard requires a shared folder
- [x] SQLite migrations/tables: settings, searches, transfers, shared_files
- [x] UI: sidebar, bottom player/status bar, loading/empty/error states, virtualized sortable tables, context menus, dark/light, en/fr i18n, keyboard access
- [x] Acceptance tests: mock search → download → interrupt → resume with matching sha256; remote peer searches and downloads from our shares; traversal rejected; 10k results window test
- [x] `docs/MANUAL_TESTS.md` written for the real network

Next: phase 3.

## Phase 3 — metadata, covers, news, genres (done)
- [x] Metadata crate: models, errors, rate-limited HTTP client, disk cache with TTL/stale fallback
- [x] Filename parsing and fuzzy matching (ISRC first, duration tolerance 3 s, 30+ shapes: 39 cases)
- [x] Genre taxonomy and single mapping table (24 canonical genres including Unknown)
- [x] Providers: Deezer, iTunes, MusicBrainz, Cover Art Archive, RSS/Atom feeds + recorded fixtures
- [x] News aggregator merge/fallback and cover image byte fetch/cache (magic-byte validation)
- [x] Tauri commands: get_news, fetch_cover_image, resolve_genre, open_external; Bootstrap taxonomy
- [x] Feed URL settings (core settings JSON, metadata live update, Settings UI)
- [x] UI: News cover grid with genre/source/period filters, store link and normalized Soulseek prefill; SearchView lazy visible-first genre filter with Unknown fallback
- [x] Acceptance: recorded fixtures for every provider, 30+ filename shapes, providers-down UI behavior; full gate passed

- Official docs checked on 2026-12-22:
  - MusicBrainz: 1 req/s per IP average, meaningful identifying User-Agent required (planned: `Crateseek/0.1.0 (https://github.com/crateseek/crateseek)`); `/ws/2/...?...&fmt=json`.
  - Cover Art Archive: `/release/{mbid}` JSON (thumbnails 250/500/1200, `front`), `/release/{mbid}/front-500`; no rate limit documented, use polite 1 req/s and cache.
  - iTunes Search API: no key, ~20 calls/min (use ~3 s interval), identifying UA, cache results; artwork upgrade `100x100` -> `600x600`, official `trackViewUrl`/`collectionViewUrl`.
  - Deezer public API: no key/client ID; conservative 1 req/s; editorial releases may be empty -> fall back to another news source. No Spotify/Beatport, no scraping.
- Planned crates: `reqwest` 0.13.5 (`rustls`), `async-trait` 0.1.92, `unicode-normalization` 0.1.26, `roxmltree` 0.21.3 for RSS/Atom (avoid feed-rs), `sha2` for cache keys.
- Planned `crates/metadata`: rate-limited HTTP client + disk cache (metadata/covers 30 d, news 6 h, stale-cache offline fallback), providers Deezer/iTunes/MusicBrainz/Cover Art Archive/RSS+Atom feeds with capability flags and trait methods, filename parsing + matching (ISRC first, fuzzy score, duration tolerance 3 s, threshold, never overwrite tags), genre taxonomy map, aggregator with news fallback, cover image byte fetch for the Rust image cache.
- Planned tests: recorded fixtures per provider served by a local test HTTP server (no live network in tests), UA/rate-limit/cache-TTL/offline tests, 30+ filename shapes, matching and genre mapping tests.
- Planned integration: Tauri `get_news`, `fetch_cover_image`, `resolve_genre`, `open_external`; Bootstrap genre taxonomy; News cover grid with genre/source/period filters, "Search on Soulseek" prefill and store links; SearchView genre filter resolving visible rows lazily and showing `unknown` when unresolved (providers down remains usable).
- Last gate passed at commit `9139956`. Follow the Agent workflow rules in `AGENTS.md`; re-run the full gate before committing each phase/subphase.

## Phase 1-3 acceptance audit fixes (done)
- [x] Phase 1: mock search returns full virtual paths; proptest malformed/truncated/oversized + decompressed cap; default server port 2242 + resolver test; embedded distributed unpack/forward, parent/branch tests; mock delay/connect-failure and unknown-server-message tests
- [x] Phase 2: upload speed limit fixed to KB/s (1024 B/s), background periodic incremental share scan, tests for slots/block/pause/cancel/restart/browse/download-folder/tags; keyring-unavailable launch prompt; reactive i18n + translated hardcoded strings; keyboard context menu focus/navigation; Transfers loading/error states
- [x] Phase 3: news endpoints use 6 h `CacheKind::News`, audio extension stripping in normalizers, NewsView always offers Retry when empty/providers down
- [x] Full gate passed after fixes: 137 Rust tests, 29 UI tests, clippy/deny/check/build green

Next: phase 4.

## Phase 4 — playlists, wishlists, follows, player (done)
- [x] Core migration `0002_phase4.sql`: playlists, playlist_items, wishlist, follows, releases, metadata_cache (+ upgrade from phase-2 schema test)
- [x] Playlists CRUD/reorder/local+download items/M3U8 export with relative paths (+ tests)
- [x] Wishlist CRUD, search query, owned marking hooked to download completion, matching tests
- [x] Follows dedupe/check logic (first check silent, 12 h due, new badge), provider-ID releases for Deezer/iTunes/MusicBrainz artists and MusicBrainz labels only (+ fixtures/tests)
- [x] Audio player crate: queue, seek, volume, 30 s preview cap, local/preview bytes, headless tests
- [x] Tauri phase 4 commands/DTOs, launch + 12 h follow checks, OS notification, player preview fetch + provider release preview resolution
- [x] UI: Playlists+Wishlist tabs, Following with follow-level new badge, interactive player in StatusBar, preview button hidden when none, i18n en/fr
- [x] Acceptance fixes: release preview resolution by provider release id for Deezer/iTunes, follow-level new badge, label limits documented
- [x] Docs/decisions, full gate, acceptance, commit
- Provider label limit verified: MusicBrainz supports label release browsing by MBID; Deezer artist albums exist but no label endpoint; iTunes artist lookup exists but no label entity. Media keys are not implemented in Phase 4 (optional "if supported"); documented in Manual tests.

Next: phase 5.

## Phase 5 — quality score, BPM, key (done)
- [x] Pure quality score in core with weights/constants in one place; tier/consistency/availability/warning table tests; `min_score` search filter + score in search results DTO
- [x] Search UI: sortable numeric Score column with component tooltip + heuristic disclaimer (maxima from JSON), min score form field
- [x] Tags BPM/key in audio probe (TBPM/TKEY etc.); provider BPM (Deezer track bpm) capability/service; tags > provider > local analysis precedence wired in worker (3 s provider timeout fallback)
- [x] Local DSP analysis with `rustfft` 6.4 (ADR `docs/adr/002-bpm-key-analysis.md` evaluates maintained GPL-compatible options): BPM clicks 70–180 within 1, half/double documented, generated chord sets key 8/8, silence/noise behavior, real accuracy limits documented
- [x] Musical + Camelot notation helpers (all 24 keys); key normalization; manual correction dialog in Library; values stored with source/confidence in `track_analysis` keyed by sha256 file hash (`track_files` path map)
- [x] Migration `0003_phase5.sql` with upgrade-from-earlier-schema test; cancellable (`analyze_file_cancellable`) single sequential throttled low-priority background worker with start/cancel/status commands and `analysis_updated` events; manual correction works before analysis
- [x] Full gate passed: 240 Rust tests (before fixes 240, after fixes 152 targeted/full later), 58 UI tests, clippy/deny/check/build green
- [x] Provider label/accuracy limits: BPM/key accuracy verified only on synthetic clicks/chords; acoustic/live/modulating material accuracy remains unverified (documented in ADR). Cooperative low priority = single sequential worker with yield/sleep; no OS thread priority.
- [x] Acceptance audit gaps fixed: provider BPM production path, cancellable decode, score maxima in DTO/UI, named tier constants

Next: phase 6.

## Phase 6 — release readiness (done)
- [x] Logging: bounded in-memory tracing ring buffer, sanitized log export (`export_logs`, Settings UI) redacting username, configured paths, app dirs, absolute Unix/Windows/file URLs, password/token/secret patterns; Rust sanitizer/eviction tests
- [x] Accessibility/i18n/error pass: aria-sort/table semantics, focus restoration/dialog traps, reduced-motion CSS, live/alert roles, html lang sync, localized error map + generic fallback, translated placeholders (no raw backend event detail); EN/FR parity tests
- [x] UI smoke tests with `@testing-library/svelte` + jsdom covering search submit/score/download activation, transfer rendering/action, StatusBar track/toggle/interval cleanup (66 UI tests total)
- [x] Packaging: Tauri config bundle metadata/icons/license; `.github/workflows/release.yml` matrix for deb+AppImage / msi+nsis / dmg, unsigned note, artifacts only, no credentials; local debug `.deb` built successfully (`Crateseek_0.1.0_amd64.deb`)
- [x] Docs: README (features, SVG screenshot placeholders, prerequisites, clean-clone build, legal), ARCHITECTURE, RELEASE, CONTRIBUTING, SECURITY, CODE_OF_CONDUCT, CHANGELOG, MANUAL_TESTS release checklist
- [x] Clean-copy verification from README commands: `npm ci`, `npm run check`, `npm test`, `npm run build` and fresh `cargo check --workspace --all-targets` (444 crates) passed; after commit `9139956`, a fresh local `git clone` repeated the same frontend commands + `cargo check --workspace --all-targets` successfully; full gate passed on working tree
- [x] Secret/personal-path scan: no real secrets/home paths; removed tracked `.kilo/agent-manager.json`; removed GPL-incompatible `OpenSSL` from deny allowlist (cargo deny passes)
- [ ] Unverified: AppImage build (patchelf/appimagetool unavailable here), Windows msi/nsis and macOS dmg builds, real-network GUI/manual checklists, screen-reader/real-app smoke run
- Full gate at end: 248 Rust tests before final UI-only cleanup, 66 UI tests, clippy/deny/check/build green; debug `.deb` bundle verified.
