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
