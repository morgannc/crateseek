# Release and packaging

This document describes how Crateseek packages are produced. **All release
artifacts are currently unsigned and unnotarized.** The release workflow builds
and uploads artifacts only; it never creates a GitHub Release, pushes tags or
uses publishing credentials.

## Packaging matrix

| Host OS | Build command | Bundles | Typical output under `src-tauri/target/release/bundle/` |
| --- | --- | --- | --- |
| Linux (Ubuntu/Debian) | `npm run tauri build -- --bundles deb,appimage` | `.deb`, AppImage | `deb/*.deb`, `appimage/*.AppImage` |
| Windows | `npm run tauri build -- --bundles msi,nsis` | MSI, NSIS installer | `msi/*.msi`, `nsis/*-setup.exe` |
| macOS | `npm run tauri build -- --bundles dmg` | DMG | `dmg/*.dmg` |

The Tauri configuration keeps `bundle.active = true`, explicit icons and
`targets = "all"`; the workflows pass `--bundles` so each host builds only its
supported package types. Version `0.1.0` comes from `src-tauri/tauri.conf.json`
and the workspace manifests.

## Unsigned builds, signing and notarization

Signing, notarization and staging are **not configured**:

- **Linux**: packages/AppImages have no repository or package signature.
- **Windows**: MSI/NSIS installers have no Authenticode signature, so SmartScreen
  may warn.
- **macOS**: DMG/app are not Developer ID signed or notarized, so Gatekeeper
  may require an explicit user override (for example Control-click → Open).
- No update signing keys or release upload tokens are configured.

Do not treat workflow artifacts as production-signed binaries. If signing is
added later, document certificate/secret handling, notarization, checksum files
and verification steps here before claiming signed releases.

## GitHub Actions release workflow

`.github/workflows/release.yml` is triggered by:

- pushing a tag matching `v*` (for example `v0.1.0`), or
- manual `workflow_dispatch`.

Workflow properties:

- `permissions: contents: read` and no repository secrets or write tokens.
- Matrix over `ubuntu-latest`, `windows-latest` and `macos-latest`.
- Linux installs the same Tauri libraries as the gate
  (`libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`,
  `libayatana-appindicator3-dev`, `patchelf`, `libssl-dev`, `pkg-config`,
  `libasound2-dev`).
- Rust stable via `dtolnay/rust-toolchain`, Rust cache via
  `Swatinem/rust-cache@v2`, Node 24 and npm cache via `actions/setup-node@v4`.
- `npm ci`, then `npm run tauri build -- --bundles <platform bundles>`.
- Uploads `src-tauri/target/release/bundle/**` plus an `UNSIGNED.txt` note with
  `actions/upload-artifact@v4`, named `crateseek-<os>`.

The workflow stops after artifact upload. Maintainers download artifacts,
verify them against `docs/MANUAL_TESTS.md`, and decide separately whether and
how to publish, including GPL source-availability obligations.

## Local builds

Common steps on any platform:

```sh
npm ci
npm run build
npm run tauri build
```

### Linux

Install prerequisites from the README (including `patchelf` and the WebKitGTK/
GTK development packages), then:

```sh
npm run tauri build -- --bundles deb,appimage
```

### Windows

Install Rust stable, Node 24, Visual Studio Build Tools (C++ workload) and
WebView2 as required by Tauri. Tauri downloads the WiX/NSIS tools during
bundling. Then:

```sh
npm run tauri build -- --bundles msi,nsis
```

### macOS

Install Rust stable, Node 24 and Xcode Command Line Tools. Build on macOS for
the host architecture; universal/cross-architecture builds are not configured
or verified. Then:

```sh
npm run tauri build -- --bundles dmg
```

## Checks before publishing

Run the full gate and the release-readiness checklist in
[docs/MANUAL_TESTS.md](MANUAL_TESTS.md). In particular:

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`, `cargo deny check`, `npm run check`, `npm test`,
  `npm run build`.
- Confirm no secrets/personal paths are tracked.
- Launch each produced package on its target OS and run the smoke checks.
- Replace the SVG placeholders in `docs/screenshots/` with real application
  screenshots.
- Review `CHANGELOG.md` and bump versions consistently if needed.

## Legal and source availability (GPL-3.0-or-later)

Crateseek is licensed under GPL-3.0-or-later (see [LICENSE](../LICENSE)). If you
distribute binaries or installers, you must provide the corresponding source
code under the same license, including the build scripts and license text, and
must not add restrictions on the GPL rights. For a build from a tag, publish or
link the exact matching source tree (for example the tag's source archive and
repository URL) alongside the artifacts, together with this repository's
`LICENSE`. Retain third-party license notices required by the dependency tree;
`cargo deny check` checks the allowed license set.

Crateseek is not affiliated with Soulseek or Nicotine+ and does not grant rights
to copyrighted music or other content. Metadata and previews are fetched from
public providers under their terms; users are responsible for what they share
and download.
