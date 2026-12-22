use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Database {
    pool: SqlitePool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRow {
    pub id: i64,
    pub query: String,
    pub filters: String,
    pub token: Option<u32>,
    pub created_at: i64,
    pub stopped: bool,
    pub result_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFileRow {
    pub path: String,
    pub local_path: String,
    pub folder: String,
    pub size: i64,
    pub mtime: i64,
    pub format: Option<String>,
    pub bitrate: Option<u32>,
    pub duration: Option<u64>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub updated_at: i64,
}

pub fn now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

impl Database {
    pub async fn open(path: &Path) -> Result<Self, CoreError> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await?;
        Self::from_pool(pool).await
    }

    pub async fn in_memory() -> Result<Self, CoreError> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        Self::from_pool(pool).await
    }

    async fn from_pool(pool: SqlitePool) -> Result<Self, CoreError> {
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, CoreError> {
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(row) => Ok(Some(row.try_get("value")?)),
            None => Ok(None),
        }
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Result<(), CoreError> {
        sqlx::query(
            "INSERT INTO settings (key, value) VALUES (?, ?) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(key)
        .bind(value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn insert_search(
        &self,
        query: &str,
        filters: &str,
        created_at: i64,
    ) -> Result<i64, CoreError> {
        let result =
            sqlx::query("INSERT INTO searches (query, filters, created_at) VALUES (?, ?, ?)")
                .bind(query)
                .bind(filters)
                .bind(created_at)
                .execute(&self.pool)
                .await?;
        Ok(result.last_insert_rowid())
    }

    pub async fn set_search_token(&self, id: i64, token: Option<u32>) -> Result<(), CoreError> {
        sqlx::query("UPDATE searches SET token = ? WHERE id = ?")
            .bind(token.map(i64::from))
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn stop_search(&self, id: i64) -> Result<(), CoreError> {
        sqlx::query("UPDATE searches SET stopped = 1 WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn set_search_result_count(&self, id: i64, count: u32) -> Result<(), CoreError> {
        sqlx::query("UPDATE searches SET result_count = ? WHERE id = ?")
            .bind(i64::from(count))
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn list_searches(&self) -> Result<Vec<SearchRow>, CoreError> {
        let rows = sqlx::query(
            "SELECT id, query, filters, token, created_at, stopped, result_count \
             FROM searches ORDER BY created_at DESC, id DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(SearchRow {
                id: row.try_get("id")?,
                query: row.try_get("query")?,
                filters: row.try_get("filters")?,
                token: row
                    .try_get::<Option<i64>, _>("token")?
                    .and_then(|value| u32::try_from(value).ok()),
                created_at: row.try_get("created_at")?,
                stopped: row.try_get::<i64, _>("stopped")? != 0,
                result_count: u32::try_from(row.try_get::<i64, _>("result_count")?)
                    .unwrap_or(u32::MAX),
            });
        }
        Ok(out)
    }

    pub async fn upsert_shared_files(&self, rows: &[SharedFileRow]) -> Result<(), CoreError> {
        let mut tx = self.pool.begin().await?;
        for row in rows {
            sqlx::query(
                "INSERT INTO shared_files \
                 (path, local_path, folder, size, mtime, format, bitrate, duration, title, artist, album, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
                 ON CONFLICT(path) DO UPDATE SET \
                 local_path = excluded.local_path, folder = excluded.folder, size = excluded.size, \
                 mtime = excluded.mtime, format = excluded.format, bitrate = excluded.bitrate, \
                 duration = excluded.duration, title = excluded.title, artist = excluded.artist, \
                 album = excluded.album, updated_at = excluded.updated_at",
            )
            .bind(&row.path)
            .bind(&row.local_path)
            .bind(&row.folder)
            .bind(row.size)
            .bind(row.mtime)
            .bind(&row.format)
            .bind(row.bitrate.map(i64::from))
            .bind(row.duration.map(|value| value as i64))
            .bind(&row.title)
            .bind(&row.artist)
            .bind(&row.album)
            .bind(row.updated_at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_shared_files(&self, paths: &[String]) -> Result<(), CoreError> {
        let mut tx = self.pool.begin().await?;
        for path in paths {
            sqlx::query("DELETE FROM shared_files WHERE path = ?")
                .bind(path)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn list_shared_files(&self) -> Result<Vec<SharedFileRow>, CoreError> {
        let rows = sqlx::query(
            "SELECT path, local_path, folder, size, mtime, format, bitrate, duration, \
             title, artist, album, updated_at FROM shared_files ORDER BY path",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(SharedFileRow {
                path: row.try_get("path")?,
                local_path: row.try_get("local_path")?,
                folder: row.try_get("folder")?,
                size: row.try_get("size")?,
                mtime: row.try_get("mtime")?,
                format: row.try_get("format")?,
                bitrate: row
                    .try_get::<Option<i64>, _>("bitrate")?
                    .and_then(|value| u32::try_from(value).ok()),
                duration: row
                    .try_get::<Option<i64>, _>("duration")?
                    .and_then(|value| u64::try_from(value).ok()),
                title: row.try_get("title")?,
                artist: row.try_get("artist")?,
                album: row.try_get("album")?,
                updated_at: row.try_get("updated_at")?,
            });
        }
        Ok(out)
    }
}
