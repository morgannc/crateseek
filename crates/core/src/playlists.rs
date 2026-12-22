use crate::db::{Database, now_seconds};
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub items: Vec<PlaylistItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub id: i64,
    pub playlist_id: i64,
    pub position: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub local_path: Option<String>,
    pub remote_username: Option<String>,
    pub remote_path: Option<String>,
    pub provider: Option<String>,
    pub provider_id: Option<String>,
    pub duration_ms: Option<u64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPlaylistItem {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub local_path: Option<String>,
    pub remote_username: Option<String>,
    pub remote_path: Option<String>,
    pub provider: Option<String>,
    pub provider_id: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Clone)]
pub struct PlaylistManager {
    db: Database,
}

fn clean_opt(value: &Option<String>) -> Option<&str> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn clean_owned(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn item_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<PlaylistItem, CoreError> {
    let duration: Option<i64> = row.try_get("duration_ms")?;
    Ok(PlaylistItem {
        id: row.try_get("id")?,
        playlist_id: row.try_get("playlist_id")?,
        position: row.try_get("position")?,
        title: row.try_get("title")?,
        artist: row.try_get("artist")?,
        album: row.try_get("album")?,
        local_path: row.try_get("local_path")?,
        remote_username: row.try_get("remote_username")?,
        remote_path: row.try_get("remote_path")?,
        provider: row.try_get("provider")?,
        provider_id: row.try_get("provider_id")?,
        duration_ms: duration.and_then(|value| u64::try_from(value).ok()),
        created_at: row.try_get("created_at")?,
    })
}

impl PlaylistManager {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    pub async fn create(&self, name: &str) -> Result<Playlist, CoreError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::InvalidInput(
                "playlist name is required".to_owned(),
            ));
        }
        let now = now_seconds();
        let result =
            sqlx::query("INSERT INTO playlists (name, created_at, updated_at) VALUES (?, ?, ?)")
                .bind(name)
                .bind(now)
                .bind(now)
                .execute(self.db.pool())
                .await?;
        let id = result.last_insert_rowid();
        Ok(Playlist {
            id,
            name: name.to_string(),
            created_at: now,
            updated_at: now,
            items: Vec::new(),
        })
    }

    pub async fn rename(&self, id: i64, name: &str) -> Result<Playlist, CoreError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CoreError::InvalidInput(
                "playlist name is required".to_owned(),
            ));
        }
        let result = sqlx::query("UPDATE playlists SET name = ?, updated_at = ? WHERE id = ?")
            .bind(name)
            .bind(now_seconds())
            .bind(id)
            .execute(self.db.pool())
            .await?;
        if result.rows_affected() == 0 {
            return Err(CoreError::NotFound(format!("playlist {id}")));
        }
        self.get(id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("playlist {id}")))
    }

    pub async fn delete(&self, id: i64) -> Result<bool, CoreError> {
        let result = sqlx::query("DELETE FROM playlists WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn get(&self, id: i64) -> Result<Option<Playlist>, CoreError> {
        let row =
            sqlx::query("SELECT id, name, created_at, updated_at FROM playlists WHERE id = ?")
                .bind(id)
                .fetch_optional(self.db.pool())
                .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let items = self.items(id).await?;
        Ok(Some(Playlist {
            id: row.try_get("id")?,
            name: row.try_get("name")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            items,
        }))
    }

    pub async fn list(&self) -> Result<Vec<Playlist>, CoreError> {
        let rows =
            sqlx::query("SELECT id, name, created_at, updated_at FROM playlists ORDER BY id ASC")
                .fetch_all(self.db.pool())
                .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let id: i64 = row.try_get("id")?;
            let items = self.items(id).await?;
            out.push(Playlist {
                id,
                name: row.try_get("name")?,
                created_at: row.try_get("created_at")?,
                updated_at: row.try_get("updated_at")?,
                items,
            });
        }
        Ok(out)
    }

    pub async fn items(&self, playlist_id: i64) -> Result<Vec<PlaylistItem>, CoreError> {
        let rows = sqlx::query(
            "SELECT id, playlist_id, position, title, artist, album, local_path, \
             remote_username, remote_path, provider, provider_id, duration_ms, created_at \
             FROM playlist_items WHERE playlist_id = ? ORDER BY position ASC, id ASC",
        )
        .bind(playlist_id)
        .fetch_all(self.db.pool())
        .await?;
        rows.iter().map(item_from_row).collect()
    }

    pub async fn add_item(
        &self,
        playlist_id: i64,
        item: &NewPlaylistItem,
    ) -> Result<PlaylistItem, CoreError> {
        let title = item.title.trim();
        if title.is_empty() {
            return Err(CoreError::InvalidInput(
                "playlist item title is required".to_owned(),
            ));
        }
        let mut tx = self.db.pool().begin().await?;
        let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM playlists WHERE id = ?")
            .bind(playlist_id)
            .fetch_optional(&mut *tx)
            .await?;
        if exists.is_none() {
            return Err(CoreError::NotFound(format!("playlist {playlist_id}")));
        }
        let position: i64 = sqlx::query_scalar(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_items WHERE playlist_id = ?",
        )
        .bind(playlist_id)
        .fetch_one(&mut *tx)
        .await?;
        let now = now_seconds();
        let duration = item
            .duration_ms
            .map(|value| i64::try_from(value).unwrap_or(i64::MAX));
        let result = sqlx::query(
            "INSERT INTO playlist_items \
             (playlist_id, position, title, artist, album, local_path, remote_username, \
              remote_path, provider, provider_id, duration_ms, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(playlist_id)
        .bind(position)
        .bind(title)
        .bind(clean_opt(&item.artist))
        .bind(clean_opt(&item.album))
        .bind(clean_opt(&item.local_path))
        .bind(clean_opt(&item.remote_username))
        .bind(clean_opt(&item.remote_path))
        .bind(clean_opt(&item.provider))
        .bind(clean_opt(&item.provider_id))
        .bind(duration)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        let id = result.last_insert_rowid();
        sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(playlist_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(PlaylistItem {
            id,
            playlist_id,
            position,
            title: title.to_string(),
            artist: clean_owned(item.artist.clone()),
            album: clean_owned(item.album.clone()),
            local_path: clean_owned(item.local_path.clone()),
            remote_username: clean_owned(item.remote_username.clone()),
            remote_path: clean_owned(item.remote_path.clone()),
            provider: clean_owned(item.provider.clone()),
            provider_id: clean_owned(item.provider_id.clone()),
            duration_ms: item.duration_ms,
            created_at: now,
        })
    }

    pub async fn remove_item(&self, item_id: i64) -> Result<bool, CoreError> {
        let mut tx = self.db.pool().begin().await?;
        let playlist_id: Option<i64> =
            sqlx::query_scalar("SELECT playlist_id FROM playlist_items WHERE id = ?")
                .bind(item_id)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(playlist_id) = playlist_id else {
            return Ok(false);
        };
        sqlx::query("DELETE FROM playlist_items WHERE id = ?")
            .bind(item_id)
            .execute(&mut *tx)
            .await?;
        let remaining: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM playlist_items WHERE playlist_id = ? ORDER BY position ASC, id ASC",
        )
        .bind(playlist_id)
        .fetch_all(&mut *tx)
        .await?;
        for (index, id) in remaining.into_iter().enumerate() {
            sqlx::query("UPDATE playlist_items SET position = ? WHERE id = ?")
                .bind(i64::try_from(index).unwrap_or(i64::MAX))
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
            .bind(now_seconds())
            .bind(playlist_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub async fn reorder(&self, playlist_id: i64, item_ids: &[i64]) -> Result<(), CoreError> {
        let mut tx = self.db.pool().begin().await?;
        let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM playlists WHERE id = ?")
            .bind(playlist_id)
            .fetch_optional(&mut *tx)
            .await?;
        if exists.is_none() {
            return Err(CoreError::NotFound(format!("playlist {playlist_id}")));
        }
        let existing: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM playlist_items WHERE playlist_id = ? ORDER BY position ASC, id ASC",
        )
        .bind(playlist_id)
        .fetch_all(&mut *tx)
        .await?;
        let existing_set: HashSet<i64> = existing.iter().copied().collect();
        let provided_set: HashSet<i64> = item_ids.iter().copied().collect();
        if existing.len() != item_ids.len()
            || provided_set.len() != item_ids.len()
            || existing_set != provided_set
        {
            return Err(CoreError::InvalidInput(
                "playlist item order does not match playlist".to_owned(),
            ));
        }
        for (index, id) in item_ids.iter().enumerate() {
            sqlx::query("UPDATE playlist_items SET position = ? WHERE id = ? AND playlist_id = ?")
                .bind(i64::try_from(index).unwrap_or(i64::MAX))
                .bind(id)
                .bind(playlist_id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE playlists SET updated_at = ? WHERE id = ?")
            .bind(now_seconds())
            .bind(playlist_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
