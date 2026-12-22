# Progress

## Phase 0 — scaffold (done)
- [x] AGENTS.md, PROGRESS.md, DECISIONS.md
- [x] Cargo workspace, Tauri app, Svelte UI, deny.toml, .gitignore, .editorconfig, LICENSE
- [x] GitHub Actions gate (Linux, Windows, macOS)
- [x] ADR 001 protocol decision
- [x] Gate passes on empty app
- [x] `npm run tauri dev` on WSL: window process ran under WSLg (DISPLAY/WAYLAND present) until the 90s timeout; only harmless libEGL/ZINK warnings

## Phase 1 — protocol and mock (done)
- [x] Codec for server, peer init, peer, distributed and file messages needed by V1
- [x] Protocol constants (client version 177.1), default handling and obsolete-message behavior
- [x] Direct and indirect peer connections, configurable listen port (UPnP omitted)
- [x] Distributed network participation: parents, branch messages, embedded/distributed searches, answering from shares
- [x] `mockslsk`: login ok/fail, peer address, search fan-out, shares, transfer, queue, errors, delays
- [x] Round-trip tests per message plus proptest malformed/truncated/oversized input tests
- [x] Integration tests: login, search, get result via direct and indirect connections; distributed search response

Next: phase 2.
