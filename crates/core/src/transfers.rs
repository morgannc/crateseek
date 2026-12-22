use crate::db::{Database, now_seconds};
use crate::error::CoreError;
use crate::shares::safe_download_name;
use crateseek_protocol::SharedFile;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferDirection {
    Download,
    Upload,
}

impl TransferDirection {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Download => "download",
            Self::Upload => "upload",
        }
    }

    fn from_db(value: &str) -> Option<Self> {
        match value {
            "download" => Some(Self::Download),
            "upload" => Some(Self::Upload),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferState {
    Queued,
    Connecting,
    Transferring,
    Paused,
    Completed,
    Failed { reason: String },
}

impl TransferState {
    fn as_db(&self) -> (&'static str, Option<&str>) {
        match self {
            Self::Queued => ("queued", None),
            Self::Connecting => ("connecting", None),
            Self::Transferring => ("transferring", None),
            Self::Paused => ("paused", None),
            Self::Completed => ("completed", None),
            Self::Failed { reason } => ("failed", Some(reason.as_str())),
        }
    }

    fn from_db(state: &str, error: Option<String>) -> Self {
        match state {
            "queued" => Self::Queued,
            "connecting" => Self::Connecting,
            "transferring" => Self::Transferring,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            "failed" => Self::Failed {
                reason: error.unwrap_or_else(|| "failed".to_owned()),
            },
            other => Self::Failed {
                reason: format!("unknown state: {other}"),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferRecord {
    pub id: i64,
    pub direction: TransferDirection,
    pub username: String,
    pub remote_path: String,
    pub local_path: String,
    pub size: u64,
    pub offset: u64,
    pub state: TransferState,
    pub token: Option<u32>,
    pub queue_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone)]
pub struct TransferManager {
    db: Database,
}

impl TransferManager {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    pub async fn list(&self) -> Result<Vec<TransferRecord>, CoreError> {
        let rows = sqlx::query(
            "SELECT id, direction, username, remote_path, local_path, size, offset, state, \
             error, token, queue_order, created_at, updated_at FROM transfers \
             ORDER BY queue_order ASC, id ASC",
        )
        .fetch_all(self.db.pool())
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(record_from_row(&row)?);
        }
        Ok(out)
    }

    pub async fn get(&self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        let row = sqlx::query(
            "SELECT id, direction, username, remote_path, local_path, size, offset, state, \
             error, token, queue_order, created_at, updated_at FROM transfers WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.db.pool())
        .await?;
        match row {
            Some(row) => Ok(Some(record_from_row(&row)?)),
            None => Ok(None),
        }
    }

    pub async fn recover(&self) -> Result<Vec<TransferRecord>, CoreError> {
        let rows = self.list().await?;
        for row in &rows {
            if matches!(
                row.state,
                TransferState::Connecting | TransferState::Transferring
            ) {
                self.update_state(row.id, &TransferState::Paused, Some(row.offset), None)
                    .await?;
            }
        }
        self.list().await
    }

    pub async fn enqueue_download(
        &self,
        username: &str,
        remote_path: &str,
        size: u64,
        download_dir: &Path,
    ) -> Result<TransferRecord, CoreError> {
        let name = safe_download_name(remote_path);
        let local_path = download_dir.join(name);
        let local_path = local_path.to_string_lossy().to_string();
        self.insert_transfer(
            TransferDirection::Download,
            username,
            remote_path,
            &local_path,
            size,
        )
        .await
    }

    pub async fn enqueue_folder(
        &self,
        username: &str,
        files: &[SharedFile],
        download_dir: &Path,
    ) -> Result<Vec<TransferRecord>, CoreError> {
        let mut records = Vec::new();
        for file in files {
            let record = self
                .enqueue_download(username, &file.path, file.size, download_dir)
                .await?;
            records.push(record);
        }
        Ok(records)
    }

    pub async fn enqueue_upload(
        &self,
        username: &str,
        remote_path: &str,
        local_path: &str,
        size: u64,
    ) -> Result<TransferRecord, CoreError> {
        self.insert_transfer(
            TransferDirection::Upload,
            username,
            remote_path,
            local_path,
            size,
        )
        .await
    }

    async fn insert_transfer(
        &self,
        direction: TransferDirection,
        username: &str,
        remote_path: &str,
        local_path: &str,
        size: u64,
    ) -> Result<TransferRecord, CoreError> {
        let now = now_seconds();
        let queue_order: i64 =
            sqlx::query_scalar("SELECT COALESCE(MAX(queue_order), 0) + 1 FROM transfers")
                .fetch_one(self.db.pool())
                .await?;
        let result = sqlx::query(
            "INSERT INTO transfers \
             (direction, username, remote_path, local_path, size, offset, state, queue_order, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, 0, 'queued', ?, ?, ?)",
        )
        .bind(direction.as_db())
        .bind(username)
        .bind(remote_path)
        .bind(local_path)
        .bind(i64::try_from(size).unwrap_or(i64::MAX))
        .bind(queue_order)
        .bind(now)
        .bind(now)
        .execute(self.db.pool())
        .await?;
        let id = result.last_insert_rowid();
        self.get(id)
            .await?
            .ok_or_else(|| CoreError::NotFound(format!("transfer {id}")))
    }

    pub async fn update_state(
        &self,
        id: i64,
        state: &TransferState,
        offset: Option<u64>,
        token: Option<u32>,
    ) -> Result<(), CoreError> {
        let (state_text, error) = state.as_db();
        let now = now_seconds();
        sqlx::query(
            "UPDATE transfers SET state = ?, error = ?, \
             offset = COALESCE(?, offset), token = COALESCE(?, token), updated_at = ? WHERE id = ?",
        )
        .bind(state_text)
        .bind(error)
        .bind(offset.map(|value| i64::try_from(value).unwrap_or(i64::MAX)))
        .bind(token.map(i64::from))
        .bind(now)
        .bind(id)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    pub async fn update_offset(&self, id: i64, offset: u64) -> Result<(), CoreError> {
        sqlx::query("UPDATE transfers SET offset = ?, updated_at = ? WHERE id = ?")
            .bind(i64::try_from(offset).unwrap_or(i64::MAX))
            .bind(now_seconds())
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    pub async fn pause(&self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        let Some(record) = self.get(id).await? else {
            return Ok(None);
        };
        if matches!(
            record.state,
            TransferState::Queued | TransferState::Connecting | TransferState::Transferring
        ) {
            self.update_state(id, &TransferState::Paused, Some(record.offset), None)
                .await?;
        }
        self.get(id).await
    }

    pub async fn resume(&self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        let Some(record) = self.get(id).await? else {
            return Ok(None);
        };
        if matches!(
            record.state,
            TransferState::Paused | TransferState::Failed { .. }
        ) {
            self.update_state(id, &TransferState::Queued, Some(record.offset), None)
                .await?;
        }
        self.get(id).await
    }

    pub async fn cancel(&self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        let Some(record) = self.get(id).await? else {
            return Ok(None);
        };
        if record.direction == TransferDirection::Download {
            let partial = partial_path(&record.local_path);
            let _ = tokio::fs::remove_file(partial).await;
        }
        sqlx::query("DELETE FROM transfers WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(Some(record))
    }

    pub async fn remove(&self, id: i64) -> Result<(), CoreError> {
        sqlx::query("DELETE FROM transfers WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(())
    }

    pub async fn active_upload_count(&self) -> Result<u32, CoreError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM transfers WHERE direction = 'upload' \
             AND state IN ('connecting', 'transferring')",
        )
        .fetch_one(self.db.pool())
        .await?;
        Ok(u32::try_from(count).unwrap_or(0))
    }
}

pub fn partial_path(local_path: &str) -> PathBuf {
    PathBuf::from(format!("{local_path}.part"))
}

fn record_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<TransferRecord, CoreError> {
    let direction_text: String = row.try_get("direction")?;
    let direction = TransferDirection::from_db(&direction_text)
        .ok_or_else(|| CoreError::InvalidInput(format!("unknown direction {direction_text}")))?;
    let state_text: String = row.try_get("state")?;
    let error: Option<String> = row.try_get("error")?;
    let size: i64 = row.try_get("size")?;
    let offset: i64 = row.try_get("offset")?;
    Ok(TransferRecord {
        id: row.try_get("id")?,
        direction,
        username: row.try_get("username")?,
        remote_path: row.try_get("remote_path")?,
        local_path: row.try_get("local_path")?,
        size: u64::try_from(size).unwrap_or(0),
        offset: u64::try_from(offset).unwrap_or(0),
        state: TransferState::from_db(&state_text, error),
        token: row
            .try_get::<Option<i64>, _>("token")?
            .and_then(|value| u32::try_from(value).ok()),
        queue_order: row.try_get("queue_order")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}
