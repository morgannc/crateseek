# Setup

- Rust: installed stable toolchain via rustup (`rustup`, `rustc`, `cargo`); edition 2024 workspace.
- Cargo tools: installed `cargo-deny` with `cargo install cargo-deny --locked`.
- Node: used existing Node.js and npm installation.
- System libraries: verified `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `pkg-config` and `libasound2-dev` are already present; no apt packages installed.
- Project dependencies: root npm workspace installs `@tauri-apps/cli`; `ui` workspace installs Svelte, Vite, TypeScript, svelte-check and vitest.
- Reference: cloned `nicotine-plus` read-only to `/tmp/nicotine-ref` for protocol reference (not committed).
- WSL: `npm run tauri dev` launches the app binary under WSLg (DISPLAY/WAYLAND available); EGL falls back with benign warnings.
