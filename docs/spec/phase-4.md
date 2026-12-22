# Phase 4: playlists, wishlists, follows, player
- Playlists: local and downloaded tracks, create, rename, reorder, M3U8 export with relative paths.
- Wishlist: items not yet owned (artist, title, cover, note); one click search; marked owned
  when a matching file is downloaded. No automatic periodic search.
- Follows: artists and labels by provider ID; check at launch and every 12 h; dedupe;
  "new" badge and OS notification; first check does not notify the back catalogue.
  Label support depends on the provider: verify, and document the limits.
- Player: provider 30 s preview (streamed via Rust) and local files; queue, seek, volume,
  media keys if supported. Hide preview button when none exists.
Tables: playlists, playlist_items, wishlist, follows, releases, metadata_cache.
Acceptance: unit tests for follow dedupe and M3U export; migrations tested from phase 2 schema.
