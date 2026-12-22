# Security policy

## Supported versions

Crateseek is pre-1.0. Security fixes are made on the latest release line
(`0.1.x`) and on the default branch. Older snapshots and locally modified builds
are not supported.

## Reporting a vulnerability

**Do not open a public issue for a security problem.** Use GitHub's private
vulnerability reporting:

1. Open the repository's **Security** tab and choose **Report a vulnerability**
   (GitHub private vulnerability reporting).
2. Describe the affected version, platform, impact and reproduction steps.
3. Include only the minimum data needed; never send real account passwords,
   private keys, tokens or personal files.

This private reporting channel is the security contact for the project; no
personal email address is published. Maintainers triage reports on a
best-effort basis and will coordinate disclosure and fixes through the private
report. There is no bug bounty program.

## Threat model

Crateseek connects to the public Soulseek network and public metadata providers.
The following inputs are treated as untrusted:

- **Peers and servers** — malformed, truncated, oversized, slow or hostile wire
  messages; spoofed search results; upload/download requests; path traversal
  attempts; abusive upload queues.
- **Metadata providers and user feeds** — unexpected JSON/XML, hostile URLs,
  oversized responses, untrusted cover or preview bytes.
- **Local files** — corrupt or malicious audio files and tags, symlinks or
  unexpected names under shared/download folders.
- **The webview boundary** — any remote content that tries to reach the Tauri
  IPC or local assets.

## Mitigations in place

- **Protocol limits** — bounded frames (8 MiB), bounded decompression (64 MiB),
  string/byte-field/collection caps, timeouts and graceful handling of unknown
  or obsolete messages.
- **Share path validation** — only indexed shares are served. Requested paths
  containing absolute paths, drive letters, NUL, `.`/`..` or empty components
  are rejected. Local download names are sanitized.
- **Rust-side media fetching** — cover images and previews are fetched, size
  capped, validated (magic bytes for covers) and cached in Rust. Covers are
  delivered to the webview as data URLs; the UI never loads remote image URLs.
  Preview hosts are restricted to provider allowlists.
- **External links** — only `https://` URLs without credentials, control
  characters or whitespace (max 2048 characters) can be opened in the system
  browser.
- **Webview isolation** — strict CSP in `src-tauri/tauri.conf.json`, minimal
  Tauri capabilities (`core:default`, `notification:default` for the main
  window) and no remote webview content except the Rust image cache.
- **Credentials** — the Soulseek password is stored only in the OS keyring.
  When the keyring is unavailable it stays in memory for the current session
  and is requested again on launch. Passwords are never written to the SQLite
  database or exported logs.
- **Logs and diagnostics** — logs must not contain passwords, tokens, secrets,
  absolute personal paths or account-sensitive content. Log export, where
  available, must be sanitized before leaving the app; review exported logs
  before sharing them publicly.
- **No telemetry** — Crateseek has no analytics, crash reporting or telemetry.
  Network calls are limited to Soulseek, configured metadata providers/feeds
  and user-requested external links.
- **Dependency policy** — `cargo deny check` runs in the gate and enforces
  advisory warnings, allowed licenses (including GPL-3.0-or-later, excluding
  AGPL), wildcard bans and crates.io-only sources.

## Data stored locally

- SQLite database in the OS application data directory (`crateseek.db`) with
  settings, search history metadata, transfers, shared file index, playlists,
  wishlist, follows, cached metadata and track analysis.
- Metadata, cover and preview cache in the OS application cache directory.
- Theme and locale preferences in webview local storage.
- Account password in the OS keyring (or session memory only).

Downloaded and shared files remain in the folders you choose. Uninstalling the
app does not automatically delete the database, cache, downloads or shared
files.

## Dependency scanning and updates

- `cargo deny check` covers RustSec advisories, licenses, bans and sources on
  every push and pull request.
- `deny.toml` is the allowlist; new dependencies must pass it before merge.
- Report a vulnerable dependency through the private vulnerability reporting
  process above rather than a public issue with exploit details.

## Release builds

Release artifacts produced by the workflow are unsigned and unnotarized; see
[docs/RELEASE.md](docs/RELEASE.md). Verify checksums and provenance before
installing builds from third parties.
