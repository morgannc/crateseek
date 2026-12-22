# Phase 2: search, transfers, shares, base UI
## Features
- Settings: account (password in keyring; if no keyring, ask each launch), port, folders, limits.
- Search: text, excluded words, format, min bitrate, size, free slot. Tabs, history, stop.
  Cap stored results per search (configurable, default 5000).
- Downloads: queue, pause, resume from offset, retry, cancel, whole folder, survive restart.
  States: queued, connecting, transferring, paused, completed, failed(reason).
- Shares: background incremental scan (path, size, mtime), tags and duration indexed.
  Answer searches and browse requests. Uploads: queue, slot count, speed limit, per-user block.
- Browse a user's shares; download file or folder.
- First run wizard strongly encourages sharing a folder.
## Data
Tables: settings, searches, transfers, shared_files.
## UI
Sidebar: Search, Transfers, Browse, Library, News, Playlists, Following, Settings.
Bottom bar: player and connection status. Every list has loading, empty and error states.
Virtualized tables, sortable columns, context menus, dark/light, i18n en and fr, keyboard access.
Acceptance:
- Against the mock: search, download, interrupt, resume, checksum equal to source.
- Another mock peer can search and download from our shares; path traversal attempts fail.
- 10k results stay scrollable.
- Write `docs/MANUAL_TESTS.md` items for the real network, then continue.
