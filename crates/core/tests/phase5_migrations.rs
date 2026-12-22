use crateseek_core::{AnalysisStore, Database};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tempfile::tempdir;

#[tokio::test]
async fn phase5_migration_applies_over_phase4_and_preserves_data() {
    let dir = tempdir().expect("tempdir");
    let migration_dir = dir.path().join("migrations");
    std::fs::create_dir_all(&migration_dir).expect("migrations dir");
    let source_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for name in ["0001_init.sql", "0002_phase4.sql"] {
        std::fs::copy(source_dir.join(name), migration_dir.join(name)).expect("copy migration");
    }
    let db_path = dir.path().join("phase4.db");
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
    migrator.run(&pool).await.expect("run phase4 migrations");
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

    let db = Database::open(&db_path).await.expect("open with phase5");
    for table in ["track_analysis", "track_files"] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
        )
        .bind(table)
        .fetch_one(db.pool())
        .await
        .expect("table query");
        assert_eq!(count, 1, "missing table {table}");
    }
    let index_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?")
            .bind("idx_track_files_file_hash")
            .fetch_one(db.pool())
            .await
            .expect("index query");
    assert_eq!(index_count, 1);

    assert_eq!(
        db.get_setting("theme").await.expect("setting"),
        Some("dark".to_string())
    );
    let searches = db.list_searches().await.expect("searches");
    assert_eq!(searches.len(), 1);
    assert_eq!(searches[0].query, "daft punk");
    let shared = db.list_shared_files().await.expect("shared");
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].path, "Music\\track.mp3");

    let store = AnalysisStore::new(db.clone());
    store
        .record_file_hash("/tmp/track.mp3", "hash-one", 10, 20)
        .await
        .expect("record");
    store
        .save_analysis("hash-one", Some(125.0), Some("analysis"), Some(0.8))
        .await
        .expect("save");
    let row = store
        .get_by_path("/tmp/track.mp3")
        .await
        .expect("get")
        .expect("analysis");
    assert_eq!(row.bpm, Some(125.0));
    assert_eq!(row.file_hash, "hash-one");
}
