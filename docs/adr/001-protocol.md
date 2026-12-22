# ADR 001 — Soulseek protocol implementation

Status: accepted (phase 0)
## Options
- `soulseek-rs` (MIT): older terminal client, limited share/upload/NAT coverage.
- `soulseek-client`/`soulseek-proto` (MIT OR Apache-2.0): recent but small
  crates without full upload/share/NAT support.
- Nicotine+ Python code: reference only, not embeddable.

## Decision
Write our own wire codec in `crates/protocol`, using Nicotine+'s
`doc/SLSKPROTOCOL.md` as reference. Framing, bounded decompression, hostile
input validation, shares, uploads, NAT traversal and cancellation are core
requirements we must own.

## Consequences
- Full control over security caps (message and decompressed sizes, length checks)
  and search/transfer cancellation.
- More implementation work, covered by unit tests and `crates/mockslsk`.
- No third-party payload crate in the dependency tree.
