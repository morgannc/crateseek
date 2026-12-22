use crate::db::{Database, now_seconds};
use crate::error::CoreError;
use crateseek_metadata::Release;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashSet;

pub const FOLLOW_CHECK_INTERVAL_SECS: i64 = 12 * 60 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowKind {
    Artist,
    Label,
}

impl FollowKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Artist => "artist",
            Self::Label => "label",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "artist" => Some(Self::Artist),
            "label" => Some(Self::Label),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follow {
    pub id: i64,
    pub kind: FollowKind,
    pub provider: String,
    pub provider_id: String,
    pub name: String,
    pub created_at: i64,
    pub last_checked_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowRelease {
    pub id: i64,
    pub follow_id: i64,
    pub provider: String,
    pub provider_id: String,
    pub title: String,
    pub artist: String,
    pub label: Option<String>,
    pub release_date: Option<String>,
    pub release_type: Option<String>,
    pub store_url: Option<String>,
    pub cover_provider: Option<String>,
    pub cover_release_id: Option<String>,
    pub is_new: bool,
    pub first_seen_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewReleaseEvent {
    pub follow_id: i64,
    pub kind: FollowKind,
    pub follow_name: String,
    pub release: FollowRelease,
}

#[derive(Clone)]
pub struct FollowManager {
    db: Database,
}

fn clean_owned(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn follow_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<Follow, CoreError> {
    let kind_text: String = row.try_get("kind")?;
    let kind = FollowKind::parse(&kind_text)
        .ok_or_else(|| CoreError::InvalidInput(format!("unknown follow kind: {kind_text}")))?;
    Ok(Follow {
        id: row.try_get("id")?,
        kind,
        provider: row.try_get("provider")?,
        provider_id: row.try_get("provider_id")?,
        name: row.try_get("name")?,
        created_at: row.try_get("created_at")?,
        last_checked_at: row.try_get("last_checked_at")?,
    })
}

fn release_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<FollowRelease, CoreError> {
    Ok(FollowRelease {
        id: row.try_get("id")?,
        follow_id: row.try_get("follow_id")?,
        provider: row.try_get("provider")?,
        provider_id: row.try_get("provider_id")?,
        title: row.try_get("title")?,
        artist: row.try_get("artist")?,
        label: row.try_get("label")?,
        release_date: row.try_get("release_date")?,
        release_type: row.try_get("release_type")?,
        store_url: row.try_get("store_url")?,
        cover_provider: row.try_get("cover_provider")?,
        cover_release_id: row.try_get("cover_release_id")?,
        is_new: row.try_get::<i64, _>("is_new")? != 0,
        first_seen_at: row.try_get("first_seen_at")?,
    })
}

impl FollowManager {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    pub async fn add(
        &self,
        kind: FollowKind,
        provider: &str,
        provider_id: &str,
        name: &str,
    ) -> Result<Follow, CoreError> {
        let provider = provider.trim();
        let provider_id = provider_id.trim();
        if provider.is_empty() || provider_id.is_empty() {
            return Err(CoreError::InvalidInput(
                "follow provider and provider id are required".to_owned(),
            ));
        }
        let name = name.trim();
        let name = if name.is_empty() { provider_id } else { name };
        sqlx::query(
            "INSERT INTO follows (kind, provider, provider_id, name, created_at, last_checked_at) \
             VALUES (?, ?, ?, ?, ?, NULL) \
             ON CONFLICT(kind, provider, provider_id) DO NOTHING",
        )
        .bind(kind.as_str())
        .bind(provider)
        .bind(provider_id)
        .bind(name)
        .bind(now_seconds())
        .execute(self.db.pool())
        .await?;
        let row = sqlx::query(
            "SELECT id, kind, provider, provider_id, name, created_at, last_checked_at \
             FROM follows WHERE kind = ? AND provider = ? AND provider_id = ?",
        )
        .bind(kind.as_str())
        .bind(provider)
        .bind(provider_id)
        .fetch_one(self.db.pool())
        .await?;
        follow_from_row(&row)
    }

    pub async fn get(&self, id: i64) -> Result<Option<Follow>, CoreError> {
        let row = sqlx::query(
            "SELECT id, kind, provider, provider_id, name, created_at, last_checked_at \
             FROM follows WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.db.pool())
        .await?;
        match row {
            Some(row) => Ok(Some(follow_from_row(&row)?)),
            None => Ok(None),
        }
    }

    pub async fn list(&self) -> Result<Vec<Follow>, CoreError> {
        let rows = sqlx::query(
            "SELECT id, kind, provider, provider_id, name, created_at, last_checked_at \
             FROM follows ORDER BY id ASC",
        )
        .fetch_all(self.db.pool())
        .await?;
        rows.iter().map(follow_from_row).collect()
    }

    pub async fn remove(&self, id: i64) -> Result<bool, CoreError> {
        let result = sqlx::query("DELETE FROM follows WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn list_due(&self, now: i64) -> Result<Vec<Follow>, CoreError> {
        let cutoff = now.saturating_sub(FOLLOW_CHECK_INTERVAL_SECS);
        let rows = sqlx::query(
            "SELECT id, kind, provider, provider_id, name, created_at, last_checked_at \
             FROM follows WHERE last_checked_at IS NULL OR last_checked_at <= ? \
             ORDER BY id ASC",
        )
        .bind(cutoff)
        .fetch_all(self.db.pool())
        .await?;
        rows.iter().map(follow_from_row).collect()
    }

    pub async fn list_releases(&self, follow_id: i64) -> Result<Vec<FollowRelease>, CoreError> {
        let rows = sqlx::query(
            "SELECT id, follow_id, provider, provider_id, title, artist, label, release_date, \
             release_type, store_url, cover_provider, cover_release_id, is_new, first_seen_at \
             FROM releases WHERE follow_id = ? ORDER BY first_seen_at DESC, id DESC",
        )
        .bind(follow_id)
        .fetch_all(self.db.pool())
        .await?;
        rows.iter().map(release_from_row).collect()
    }

    pub async fn mark_new_seen(&self, follow_id: i64) -> Result<u64, CoreError> {
        let result =
            sqlx::query("UPDATE releases SET is_new = 0 WHERE follow_id = ? AND is_new = 1")
                .bind(follow_id)
                .execute(self.db.pool())
                .await?;
        Ok(result.rows_affected())
    }

    pub async fn has_new(&self, follow_id: i64) -> Result<bool, CoreError> {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM releases WHERE follow_id = ? AND is_new = 1) AS has_new",
        )
        .bind(follow_id)
        .fetch_one(self.db.pool())
        .await?;
        Ok(row.try_get::<i64, _>("has_new")? != 0)
    }

    pub async fn process_follow_releases(
        &self,
        follow_id: i64,
        releases: &[Release],
        now: i64,
    ) -> Result<Vec<FollowRelease>, CoreError> {
        let follow = self
            .get(follow_id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("follow {follow_id}")))?;
        let first_check = follow.last_checked_at.is_none();
        let mut tx = self.db.pool().begin().await?;
        let mut seen = HashSet::new();
        let mut new_releases = Vec::new();
        for release in releases {
            let provider_id = release.id.trim();
            let title = release.title.trim();
            if provider_id.is_empty() || title.is_empty() || !seen.insert(provider_id.to_string()) {
                continue;
            }
            let artist = release.artist.trim().to_string();
            let label = clean_owned(release.label.clone());
            let release_date = clean_owned(release.release_date.clone());
            let store_url = clean_owned(release.store_url.clone());
            let cover_provider = release.cover.as_ref().map(|cover| cover.provider.clone());
            let cover_release_id = release.cover.as_ref().map(|cover| cover.release_id.clone());
            let is_new = !first_check;
            let result = sqlx::query(
                "INSERT OR IGNORE INTO releases \
                 (follow_id, provider, provider_id, title, artist, label, release_date, \
                  release_type, store_url, cover_provider, cover_release_id, is_new, first_seen_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, NULL, ?, ?, ?, ?, ?)",
            )
            .bind(follow_id)
            .bind(&follow.provider)
            .bind(provider_id)
            .bind(title)
            .bind(&artist)
            .bind(&label)
            .bind(&release_date)
            .bind(&store_url)
            .bind(&cover_provider)
            .bind(&cover_release_id)
            .bind(i64::from(is_new))
            .bind(now)
            .execute(&mut *tx)
            .await?;
            if result.rows_affected() == 1 && is_new {
                new_releases.push(FollowRelease {
                    id: result.last_insert_rowid(),
                    follow_id,
                    provider: follow.provider.clone(),
                    provider_id: provider_id.to_string(),
                    title: title.to_string(),
                    artist,
                    label,
                    release_date,
                    release_type: None,
                    store_url,
                    cover_provider,
                    cover_release_id,
                    is_new: true,
                    first_seen_at: now,
                });
            }
        }
        sqlx::query("UPDATE follows SET last_checked_at = ? WHERE id = ?")
            .bind(now)
            .bind(follow_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(new_releases)
    }
}
