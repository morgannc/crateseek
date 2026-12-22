# Phase 0: scaffold
- `AGENTS.md` (60 lines max: stack, layout, commands, conventions), PROGRESS.md, DECISIONS.md.
- Cargo workspace, Tauri app, Svelte UI, `deny.toml`, `.gitignore`, `.editorconfig`, LICENSE.
- CI: GitHub Actions gate on Linux, Windows, macOS.
- ADR in `docs/adr/001-protocol.md`: existing Rust Soulseek crates vs own codec
  (license, maintenance, uploads, shares, NAT). Decide in 20 lines max.
Acceptance: gate passes on an empty app; `npm run tauri dev` opens a window (report if WSL blocks it).
