use crate::db::Database;
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataCacheEntry {
    pub key: String,
    pub provider: String,
    pub payload: String,
    pub fetched_at: i64,
    pub expires_at: i64,
}

#[derive(Clone)]
pub struct MetadataCache {
    db: Database,
}

impl MetadataCache {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub async fn put(
        &self,
        key: &str,
        provider: &str,
        payload: &str,
        fetched_at: i64,
        expires_at: i64,
    ) -> Result<(), CoreError> {
        sqlx::query(
            "INSERT INTO metadata_cache (key, provider, payload, fetched_at, expires_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(key) DO UPDATE SET provider = excluded.provider, \
             payload = excluded.payload, fetched_at = excluded.fetched_at, \
             expires_at = excluded.expires_at",
        )
        .bind(key)
        .bind(provider)
        .bind(payload)
        .bind(fetched_at)
        .bind(expires_at)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    pub async fn get(&self, key: &str, now: i64) -> Result<Option<MetadataCacheEntry>, CoreError> {
        let row = sqlx::query(
            "SELECT key, provider, payload, fetched_at, expires_at \
             FROM metadata_cache WHERE key = ? AND expires_at > ?",
        )
        .bind(key)
        .bind(now)
        .fetch_optional(self.db.pool())
        .await?;
        match row {
            Some(row) => Ok(Some(MetadataCacheEntry {
                key: row.try_get("key")?,
                provider: row.try_get("provider")?,
                payload: row.try_get("payload")?,
                fetched_at: row.try_get("fetched_at")?,
                expires_at: row.try_get("expires_at")?,
            })),
            None => Ok(None),
        }
    }

    pub async fn delete_expired(&self, now: i64) -> Result<u64, CoreError> {
        let result = sqlx::query("DELETE FROM metadata_cache WHERE expires_at <= ?")
            .bind(now)
            .execute(self.db.pool())
            .await?;
        Ok(result.rows_affected())
    }
}
