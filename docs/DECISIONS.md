# Decisions

- Phase 0: Use `ts-rs` for Rust-to-TypeScript type generation (actively maintained, minimal integration); bindings are exported by `cargo test` into `ui/src/lib/bindings/`.
- Phase 0: Keep npm workspace root at the repository root (`ui` workspace) so the Tauri CLI and the gate run from one place.
- Phase 0: Root workspace uses Rust edition 2024 with MSRV 1.85 and a shared `[workspace.dependencies]` table.
- Phase 0: `src-tauri` exposes only a `ping` command and `AppError`; business crates stay Tauri-free.
- Phase 0: `crateseek` app uses `org.crateseek.desktop` as bundle identifier (no personal data).
- Phase 0: `cargo test` is the binding generation step; generated `AppError.ts` is committed so a fresh UI build works before Rust tests run.
- Phase 1: Client version is major 177 (experimental) and minor 1, per the protocol doc.
- Phase 1: Wire caps are 8 MiB frames, 64 MiB decompressed payloads, 1 MiB strings, 8 MiB byte fields, and 1M collection items; compressed peer payloads exclude the outer code word (matching Nicotine+ and the wire layout).
- Phase 1: Obsolete peer messages are omitted from the codec; unknown codes return an error that the session logs and ignores so newer servers do not break the connection.
- Phase 1: `ServerResponse::EmbeddedMessage` carries raw trailing bytes after the distributed code (matching Nicotine+ behavior rather than the doc table's length-prefixed "bytes" notation).
- Phase 1: UPnP is omitted; listen port is configurable (`ClientConfig::listen_port`, `0` picks an ephemeral port).
- Phase 1: Distributed searches are re-encoded canonically when forwarded (unknown trailing attributes are not preserved).
- Phase 1: The F data stream is codec-only in this phase; P and D connections are wired in the session.
- Phase 1: `mockslsk` peers are in-process actors; the mock server simulates the indirect ConnectToPeer response directly instead of maintaining a second logged-in peer connection.
