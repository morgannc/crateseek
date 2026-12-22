CREATE TABLE IF NOT EXISTS playlists (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS playlist_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    title TEXT NOT NULL,
    artist TEXT,
    album TEXT,
    local_path TEXT,
    remote_username TEXT,
    remote_path TEXT,
    provider TEXT,
    provider_id TEXT,
    duration_ms INTEGER,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_playlist_items_playlist_position
    ON playlist_items(playlist_id, position);

CREATE TABLE IF NOT EXISTS wishlist (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    artist TEXT NOT NULL,
    title TEXT NOT NULL,
    cover_provider TEXT,
    cover_release_id TEXT,
    note TEXT,
    owned INTEGER NOT NULL DEFAULT 0 CHECK(owned IN (0, 1)),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_wishlist_owned ON wishlist(owned);

CREATE TABLE IF NOT EXISTS follows (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK(kind IN ('artist', 'label')),
    provider TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    name TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    last_checked_at INTEGER,
    UNIQUE(kind, provider, provider_id)
);

CREATE TABLE IF NOT EXISTS releases (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    follow_id INTEGER NOT NULL REFERENCES follows(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    title TEXT NOT NULL,
    artist TEXT NOT NULL DEFAULT '',
    label TEXT,
    release_date TEXT,
    release_type TEXT,
    store_url TEXT,
    cover_provider TEXT,
    cover_release_id TEXT,
    is_new INTEGER NOT NULL DEFAULT 0 CHECK(is_new IN (0, 1)),
    first_seen_at INTEGER NOT NULL,
    UNIQUE(follow_id, provider, provider_id)
);

CREATE INDEX IF NOT EXISTS idx_releases_follow_id ON releases(follow_id);
CREATE INDEX IF NOT EXISTS idx_releases_follow_new ON releases(follow_id, is_new);

CREATE TABLE IF NOT EXISTS metadata_cache (
    key TEXT PRIMARY KEY NOT NULL,
    provider TEXT NOT NULL,
    payload TEXT NOT NULL,
    fetched_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_metadata_cache_expires_at ON metadata_cache(expires_at);
