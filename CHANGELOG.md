# Changelog

All notable changes to Crateseek are documented in this file. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project
uses [Semantic Versioning](https://semver.org/) while pre-1.0.

## [Unreleased]

## [0.1.0] - 2026-12-22

First release-ready milestone covering protocol, client features, metadata,
player, library analysis and release documentation.

### Added

- **Protocol and mock network (phase 1)** — Soulseek wire codec for server,
  peer, distributed and file messages; indirect/direct peer connections;
  distributed search participation and share responses; bounded hostile-input
  handling; configurable listen port; in-process `mockslsk` server/peer test
  harness; protocol ADR.
- **Search, transfers and shares (phase 2)** — search tabs, history, excluded
  words, format, bitrate, size and free-slot filters, configurable result cap;
  download queue with pause/resume from offset, retry, cancel, folder download
  and restart recovery; incremental share scan with tag/duration/format/bitrate
  indexing; search answering, browse, upload queue, slot limit, speed limit and
  per-user block; first-run wizard; SQLite migrations `0001_init`; sidebar,
  virtualized sortable tables, context menus, loading/empty/error states.
- **Metadata, news, covers and genres (phase 3)** — Deezer, iTunes,
  MusicBrainz, Cover Art Archive and RSS/Atom feed providers; rate-limited HTTP
  with timeouts, response caps and disk cache (30-day metadata/covers, 6-hour
  news, stale fallback); filename parsing and fuzzy matching; local 24-genre
  taxonomy; News grid with filters, store links and Soulseek prefill; lazy
  search-result genre resolution; Rust-side cover fetch/cache; feed URL settings.
- **Playlists, wishlist, follows and player (phase 4)** — playlist CRUD,
  reordering, local/downloaded items and M3U8 export with relative paths;
  wishlist with search prefill and owned marking on matching downloads; artist
  and label follows (MusicBrainz labels only), launch + 12-hour checks,
  back-catalogue import, new badges and OS notifications; local/preview player
  with queue, seek and volume, previews capped at 30 seconds; SQLite migration
  `0002_phase4`.
- **Quality score, BPM and key (phase 5)** — heuristic quality score with
  component tooltip and `min_score` filter; BPM/key tags, Deezer provider BPM
  and local `rustfft` DSP analysis; musical and Camelot key notation, manual
  correction, confidence/source display; single sequential cancellable analysis
  worker with hash-keyed cache; SQLite migration `0003_phase5`; ADR for local
  analysis.
- **Release readiness (phase 6)** — release-quality README, architecture,
  contributing, security, code of conduct, changelog, manual tests and release
  packaging docs; SVG screenshot placeholders; Tauri bundle metadata; unsigned
  release workflow producing Linux, Windows and macOS artifacts without
  publishing credentials.

### Changed

- SQLite migrations are applied automatically at start-up with upgrade tests
  from earlier phase schemas.
- Tauri events are batched on a 100 ms tick (at most 10 emissions per second).
- Settings, credentials and feed URLs follow the core/keyring split; theme and
  locale remain UI-only preferences.

### Fixed

- Default Soulseek server port is 2242; mock share search responses include full
  virtual paths.
- Upload speed limit uses KB/s (1024 bytes per second) and shares rescan
  periodically as well as at startup.
- News uses the 6-hour cache TTL and strips audio extensions in normalizers;
  News empty states always offer Retry.
- Provider BPM is exercised on the production analysis path; local analysis is
  cancellable during decode.
- Search quality-score maxima are serialized from the core constants to the UI.
- Follow release previews resolve by provider release ID, notification text is
  sanitized and follow-level new badges are shown.
- Raised the Rust MSRV to 1.94 by updating sqlx/libsqlite3-sys for
  RUSTSEC-2026-0459.

### Security

- Bounded protocol frames/decompression/collections and strict shared-path
  validation; hostile traversal requests are denied.
- Strict CSP, minimal Tauri capabilities, Rust-side image/preview validation and
  provider host allowlists; external links restricted to HTTPS without
  credentials.
- Passwords stored in the OS keyring with session-only fallback; no telemetry;
  `cargo deny check` enforces licenses and advisories.
- Release artifact builds are unsigned and unnotarized by design; see
  [docs/RELEASE.md](docs/RELEASE.md).

### Known limitations

- Media keys are not wired.
- BPM/key accuracy is verified on synthetic material only; real-music results
  may need manual correction.
- Packages are unsigned/unnotarized; no automatic release publishing.
- UPnP port mapping is not implemented.
- Stored search result rows are not persisted across restarts.
- Upload queue fairness is first-in-first-out.
