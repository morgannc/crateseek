# Crateseek

Crateseek is an open source desktop client for the Soulseek network, built with
Rust and Svelte on Tauri 2. It is a modern rewrite inspired by
[Nicotine+](https://github.com/nicotine-plus/nicotine-plus), with music
discovery features on top of classic Soulseek search, sharing and transfers.

License: GPL-3.0-or-later. See [Legal](#legal).

## Features

- **Search** — multiple search tabs, history, excluded words, format, bitrate,
  size and free-slot filters, result caps, sortable virtualized tables and a
  heuristic quality score with component tooltip.
- **Downloads and uploads** — queue, pause/resume from offset, retry, cancel,
  folder downloads, restart recovery, upload slots, speed limit, per-user block
  and path-safe shares.
- **Browse and sharing** — incremental library scan with tags, duration, format
  and bitrate; browse peers, load folder contents and download files or folders.
- **Metadata, news and genres** — releases from Deezer, MusicBrainz, iTunes and
  user RSS/Atom feeds, a local genre taxonomy, filename matching, cached covers
  and 30-second provider previews.
- **Library, playlists and wishlist** — local and downloaded tracks, playlist
  CRUD, reordering and M3U8 export; wishlist items are marked owned when a
  matching download completes.
- **Following** — MusicBrainz artists and labels plus Deezer and iTunes artists,
  with back-catalogue import, new-release badges, OS notifications and 12-hour
  checks.
- **Player** — local playback, queue controls, seek, volume and previews capped
  at 30 seconds.
- **BPM and key** — tag and provider values with local DSP fallback, musical and
  Camelot notation, confidence/source display and manual correction.
- **Interface** — English/French UI, dark/light themes, keyboard access,
  reduced-motion support and loading/empty/error states.

## Screenshots

These images are committed SVG placeholders to replace with real application
screenshots before publishing a release.

| Search | Transfers |
| --- | --- |
| ![Search placeholder](docs/screenshots/search.svg) | ![Transfers placeholder](docs/screenshots/transfers.svg) |

| News | Library and playlists |
| --- | --- |
| ![News placeholder](docs/screenshots/news.svg) | ![Library placeholder](docs/screenshots/library.svg) |

## Prerequisites

- **Rust**: stable toolchain with edition 2024 support. The workspace MSRV is
  **Rust 1.94** (raised by the sqlx/libsqlite3-sys security update). Install
  through [rustup](https://rustup.rs/) and add the gate components:

  ```sh
  rustup component add rustfmt clippy
  ```

- **Node.js 24 and npm** (CI uses Node 24).
- **Linux (Debian/Ubuntu) system packages** matching the CI gate, including
  `patchelf`:

  ```sh
  sudo apt-get update
  sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev \
    libayatana-appindicator3-dev patchelf libssl-dev pkg-config libasound2-dev
  ```

- **cargo-deny** for the gate:

  ```sh
  cargo install cargo-deny --locked
  ```

Platform notes are collected in [docs/SETUP.md](docs/SETUP.md).

## Build from a clean clone

```sh
npm ci
npm run tauri dev
```

`npm ci` installs the root Tauri CLI and the `ui` workspace dependencies. The
first Rust build compiles the workspace.

Build the frontend and a native application binary:

```sh
npm run build
npm run tauri build
```

Build platform installers/packages (run on the matching host OS):

```sh
# Linux
npm run tauri build -- --bundles deb,appimage

# Windows
npm run tauri build -- --bundles msi,nsis

# macOS
npm run tauri build -- --bundles dmg
```

Bundles are written under `src-tauri/target/release/bundle/`. Packaging details,
unsigned-build notes and the release workflow are in
[docs/RELEASE.md](docs/RELEASE.md).

## Checks (gate)

Run the full gate before opening a pull request:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo deny check
npm run check
npm test
npm run build
```

The same checks run in `.github/workflows/gate.yml` on Linux, Windows and macOS.
`cargo test -p crateseek` regenerates the committed TypeScript bindings under
`ui/src/lib/bindings/`.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crate layout, data flow,
  persistence, security boundaries and background tasks.
- [docs/RELEASE.md](docs/RELEASE.md) — packaging matrix, local bundle builds,
  release workflow and unsigned-artifact policy.
- [docs/MANUAL_TESTS.md](docs/MANUAL_TESTS.md) — real-network and release
  readiness checklists.
- [docs/SETUP.md](docs/SETUP.md) — development environment notes.
- [SECURITY.md](SECURITY.md) — vulnerability reporting, threat model and data
  handling.
- [CONTRIBUTING.md](CONTRIBUTING.md) — workflow, conventions, commits and pull
  request expectations.
- [CHANGELOG.md](CHANGELOG.md) — release history.

## Legal

Crateseek is free software licensed under **GPL-3.0-or-later**. See
[LICENSE](LICENSE). Redistributing binaries requires making the corresponding
source available under the same license.

Crateseek is an independent client and is **not affiliated with, endorsed by or
sponsored by** Soulseek, its operators, or the Nicotine+ project. The Soulseek
name and network belong to their respective owners. Crateseek credits Nicotine+
and its contributors for protocol documentation and user experience
inspiration.

Crateseek does not host, control or monitor content on the Soulseek network.
Respect copyright law and only share or download files you have the right to
distribute. Users are responsible for the files they share and download.
Third-party metadata and previews come from their public providers under those
providers' terms.
