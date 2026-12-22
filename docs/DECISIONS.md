# Decisions

- Phase 0: Use `ts-rs` for Rust-to-TypeScript type generation (actively maintained, minimal integration); bindings are exported by `cargo test` into `ui/src/lib/bindings/`.
- Phase 0: Keep npm workspace root at the repository root (`ui` workspace) so the Tauri CLI and the gate run from one place.
- Phase 0: Root workspace uses Rust edition 2024 with MSRV 1.85 and a shared `[workspace.dependencies]` table.
- Phase 0: `src-tauri` exposes only a `ping` command and `AppError`; business crates stay Tauri-free.
- Phase 0: `crateseek` app uses `org.crateseek.desktop` as bundle identifier (no personal data).
- Phase 0: `cargo test` is the binding generation step; generated `AppError.ts` is committed so a fresh UI build works before Rust tests run.
