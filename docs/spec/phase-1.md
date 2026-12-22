# Phase 1: protocol and mock
- Codec for server, peer init, peer, distributed and file messages needed by V1.
- Follow the protocol doc for client version numbers, default server and obsolete messages.
- Connections: direct, indirect (server relayed), configurable listen port. UPnP optional.
- Distributed search network participation as required to receive and answer searches.
- `mockslsk`: login ok/fail, peer address, search fan-out, shares, transfer, queue, errors, delays.
Acceptance:
- Round-trip test per message; malformed, truncated and oversized inputs return errors (proptest).
- Integration test: login, search, get result, over both direct and indirect connection.
