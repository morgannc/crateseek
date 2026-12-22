# Contributing to Crateseek

Crateseek is licensed under GPL-3.0-or-later. By contributing you agree that
your changes are provided under the same license. A Developer Certificate of
Origin (DCO) sign-off is **not** required, and no CLA is used.

## Read first

- [AGENTS.md](AGENTS.md) — layout, conventions and gate commands.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — how crates and data flow fit
  together.
- [docs/MANUAL_TESTS.md](docs/MANUAL_TESTS.md) — real-network behaviour expected
  from changes.
- [SECURITY.md](SECURITY.md) — how to report vulnerabilities privately.

## Development workflow

1. Keep each change focused and explain the intent in the issue or PR.
2. Follow the repository conventions: English code/comments/commits, files under
   400 lines, no `unwrap`/`expect` on runtime paths, bounded channels, timeouts
   on network calls, no telemetry, no logging of passwords, secrets, personal
   data or absolute paths.
3. Respect the crate boundaries: `protocol`, `core`, `metadata` and `audio` stay
   Tauri-free; `src-tauri` contains thin commands/events only; UI talks to Rust
   only through `ui/src/lib/ipc.ts`.
4. Never skip tests. Add or update unit/integration/UI tests for behaviour
   changes; run the full gate before asking for review.
5. Update docs with the code: `README.md` for user-facing changes,
   `docs/ARCHITECTURE.md` for structure/security changes, `docs/RELEASE.md` for
   packaging changes, `docs/MANUAL_TESTS.md` for manual coverage and
   `CHANGELOG.md` for user-visible entries. Record spec gaps or decisions in
   `docs/DECISIONS.md`.
6. Do not commit secrets, credentials, private keys, `.env` files, personal
   paths, real account data or copyrighted media files.

### Agent-assisted changes

AI agents follow the same rules plus the Agent workflow in `AGENTS.md`:

- The main agent plans, delegates, reviews and commits; it does not implement.
- Every implementation or test task is one task per subagent with goal, files,
  acceptance criteria and test command.
- Code search goes to an exploration subagent.
- Subagents return a short summary: files changed, test result, blockers.
- Tasks run sequentially unless their files are disjoint.

The exact same gate and review standards apply to agent-authored changes.

## Build and gate

Use Node 24/npm, Rust stable (MSRV 1.94, edition 2024), `cargo-deny` and the
Linux packages listed in the README. From a clean clone:

```sh
npm ci
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo deny check
npm run check
npm test
npm run build
```

Run the relevant focused checks while iterating, then the full gate before
opening a PR. `cargo test -p crateseek` regenerates the committed TypeScript
bindings in `ui/src/lib/bindings/`; commit binding changes with the Rust DTO
change that caused them.

## Commits and pull requests

- Use concise imperative commit subjects, optionally with a scope or type such
  as `feat:`, `fix:`, `docs:`, `test:` (for example
  `fix: close phase 1-3 acceptance gaps`).
- Keep commits scoped to one logical change. Maintainers commit directly or
  merge squashed/fast-forward PRs.
- A pull request should include: what changed and why, affected crates/UI areas,
  test commands and results, manual-test notes if network/UI behaviour changed,
  and documentation updates.
- Do not include unrelated formatting, generated build output, `node_modules`,
  `target`, screenshots with personal data or real account credentials.
- Expect review to check security boundaries, error handling, i18n (English and
  French), accessibility, tests and docs.

## Issues

- **Bugs**: include version/commit, OS, steps to reproduce, expected vs actual
  behaviour and sanitized logs. Never paste passwords, tokens, personal paths or
  private file names.
- **Features**: describe the user problem and how it fits the Soulseek client
  scope. New packets or providers need a spec/documentation reference.
- **Security**: do not open a public issue; use GitHub private vulnerability
  reporting as described in [SECURITY.md](SECURITY.md).
- Do not request or share copyrighted media or facilitate unauthorized sharing.

## Docs-only changes

Documentation-only PRs still need internal links to exist, commands to match
the actual scripts, no personal paths/secrets and JSON/YAML to parse. Keep
Markdown in English and under 400 lines per file where practical.
