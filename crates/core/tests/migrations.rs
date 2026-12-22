use crateseek_core::{Database, MetadataCache};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tempfile::tempdir;

#[tokio::test]
async fn phase4_migration_applies_over_phase2_and_preserves_data() {
    let dir = tempdir().expect("tempdir");
    let migration_dir = dir.path().join("migrations");
    std::fs::create_dir_all(&migration_dir).expect("migrations dir");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations/0001_init.sql");
    std::fs::copy(source, migration_dir.join("0001_init.sql")).expect("copy phase2 migration");
    let db_path = dir.path().join("phase2.db");
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("pool");
    let migrator = sqlx::migrate::Migrator::new(migration_dir)
        .await
        .expect("migrator");
    migrator.run(&pool).await.expect("run phase2 migration");
    sqlx::query("INSERT INTO settings (key, value) VALUES ('theme', 'dark')")
        .execute(&pool)
        .await
        .expect("setting");
    sqlx::query("INSERT INTO searches (query, filters, created_at) VALUES ('daft punk', '{}', 42)")
        .execute(&pool)
        .await
        .expect("search");
    sqlx::query(
        "INSERT INTO shared_files \
         (path, local_path, folder, size, mtime, format, bitrate, duration, title, artist, album, updated_at) \
         VALUES ('Music\\track.mp3', '/tmp/track.mp3', 'Music', 10, 20, 'mp3', 320, 3, 'Track', 'Artist', 'Album', 30)",
    )
    .execute(&pool)
    .await
    .expect("shared file");
    pool.close().await;

    let db = Database::open(&db_path).await.expect("open with phase4");
    for table in [
        "playlists",
        "playlist_items",
        "wishlist",
        "follows",
        "releases",
        "metadata_cache",
    ] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
        )
        .bind(table)
        .fetch_one(db.pool())
        .await
        .expect("table query");
        assert_eq!(count, 1, "missing table {table}");
    }
    assert_eq!(
        db.get_setting("theme").await.expect("setting"),
        Some("dark".to_string())
    );
    let searches = db.list_searches().await.expect("searches");
    assert_eq!(searches.len(), 1);
    assert_eq!(searches[0].query, "daft punk");
    assert_eq!(searches[0].created_at, 42);
    let shared = db.list_shared_files().await.expect("shared");
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].path, "Music\\track.mp3");
    assert_eq!(shared[0].title.as_deref(), Some("Track"));
}

#[tokio::test]
async fn playlist_items_cascade_when_playlist_deleted() {
    let db = Database::in_memory().await.expect("db");
    let manager = crateseek_core::PlaylistManager::new(db.clone());
    let playlist = manager.create("Cascade").await.expect("playlist");
    manager
        .add_item(
            playlist.id,
            &crateseek_core::NewPlaylistItem {
                title: "Track".to_string(),
                ..Default::default()
            },
        )
        .await
        .expect("item");
    assert!(manager.delete(playlist.id).await.expect("delete"));
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM playlist_items WHERE playlist_id = ?")
            .bind(playlist.id)
            .fetch_one(db.pool())
            .await
            .expect("count");
    assert_eq!(count, 0);
}

#[tokio::test]
async fn metadata_cache_put_get_and_expire() {
    let db = Database::in_memory().await.expect("db");
    let cache = MetadataCache::new(db);
    cache
        .put("key-one", "deezer", "{\"a\":1}", 100, 200)
        .await
        .expect("put");
    let row = cache
        .get("key-one", 150)
        .await
        .expect("get")
        .expect("fresh");
    assert_eq!(row.provider, "deezer");
    assert_eq!(row.payload, "{\"a\":1}");
    assert!(cache.get("key-one", 200).await.expect("expired").is_none());
    cache
        .put("key-one", "deezer", "{\"a\":2}", 150, 400)
        .await
        .expect("upsert");
    assert_eq!(
        cache
            .get("key-one", 200)
            .await
            .expect("get upsert")
            .expect("fresh")
            .payload,
        "{\"a\":2}"
    );
    cache
        .put("key-two", "itunes", "old", 10, 50)
        .await
        .expect("put old");
    assert_eq!(cache.delete_expired(200).await.expect("expire"), 1);
    assert!(cache.get("key-two", 40).await.expect("gone").is_none());
}
