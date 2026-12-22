use crate::db::{Database, now_seconds};
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::collections::HashSet;
use std::path::Path;
use tokio::io::AsyncReadExt;
pub const BPM_SOURCE_TAG: &str = "tag";
pub const BPM_SOURCE_PROVIDER: &str = "provider";
pub const BPM_SOURCE_ANALYSIS: &str = "analysis";
pub const BPM_SOURCE_MANUAL: &str = "manual";
pub const KEY_SOURCE_MANUAL: &str = "manual";
pub const BPM_CONFIDENCE_TAG: f64 = 1.0;
pub const BPM_CONFIDENCE_PROVIDER: f64 = 0.9;
pub const BPM_CONFIDENCE_ANALYSIS: f64 = 0.8;
pub const BPM_CONFIDENCE_MANUAL: f64 = 1.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackAnalysis {
    pub file_hash: String,
    pub bpm: Option<f64>,
    pub bpm_source: Option<String>,
    pub bpm_confidence: Option<f64>,
    pub key_name: Option<String>,
    pub key_camelot: Option<String>,
    pub key_source: Option<String>,
    pub key_confidence: Option<f64>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BpmResolution {
    pub bpm: f64,
    pub source: String,
    pub confidence: f64,
}
fn valid_bpm(value: Option<f64>) -> Option<f64> {
    value.filter(|bpm| bpm.is_finite() && *bpm > 0.0)
}
pub fn resolve_bpm(
    tag_bpm: Option<f64>,
    provider_bpm: Option<f64>,
    analysis: Option<&TrackAnalysis>,
) -> Option<BpmResolution> {
    if let Some(bpm) = valid_bpm(tag_bpm) {
        return Some(BpmResolution {
            bpm,
            source: BPM_SOURCE_TAG.to_owned(),
            confidence: BPM_CONFIDENCE_TAG,
        });
    }
    if let Some(bpm) = valid_bpm(provider_bpm) {
        return Some(BpmResolution {
            bpm,
            source: BPM_SOURCE_PROVIDER.to_owned(),
            confidence: BPM_CONFIDENCE_PROVIDER,
        });
    }
    let analysis = analysis?;
    let bpm = valid_bpm(analysis.bpm)?;
    Some(BpmResolution {
        bpm,
        source: analysis
            .bpm_source
            .clone()
            .unwrap_or_else(|| BPM_SOURCE_ANALYSIS.to_owned()),
        confidence: analysis.bpm_confidence.unwrap_or(BPM_CONFIDENCE_ANALYSIS),
    })
}
pub async fn file_hash(path: &Path) -> Result<String, CoreError> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
fn clean_owned(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}
fn clean_ref(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}
fn validate_analysis(bpm: Option<f64>, confidence: Option<f64>) -> Result<(), CoreError> {
    if let Some(bpm) = bpm
        && (!bpm.is_finite() || bpm <= 0.0)
    {
        return Err(CoreError::InvalidInput(
            "bpm must be a positive finite number".to_owned(),
        ));
    }
    if let Some(confidence) = confidence
        && (!confidence.is_finite() || !(0.0..=1.0).contains(&confidence))
    {
        return Err(CoreError::InvalidInput(
            "confidence must be between 0 and 1".to_owned(),
        ));
    }
    Ok(())
}
fn analysis_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<TrackAnalysis, CoreError> {
    Ok(TrackAnalysis {
        file_hash: row.try_get("file_hash")?,
        bpm: row.try_get("bpm")?,
        bpm_source: row.try_get("bpm_source")?,
        bpm_confidence: row.try_get("bpm_confidence")?,
        key_name: row.try_get("key_name")?,
        key_camelot: row.try_get("key_camelot")?,
        key_source: row.try_get("key_source")?,
        key_confidence: row.try_get("key_confidence")?,
        updated_at: row.try_get("updated_at")?,
    })
}

#[derive(Clone)]
pub struct AnalysisStore {
    db: Database,
}

impl AnalysisStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
    pub async fn file_hash<P: AsRef<Path>>(&self, path: P) -> Result<String, CoreError> {
        file_hash(path.as_ref()).await
    }
    pub async fn get_by_hash(&self, file_hash: &str) -> Result<Option<TrackAnalysis>, CoreError> {
        let row = sqlx::query(
            "SELECT file_hash, bpm, bpm_source, bpm_confidence, key_name, key_camelot, \
             key_source, key_confidence, updated_at FROM track_analysis WHERE file_hash = ?",
        )
        .bind(file_hash)
        .fetch_optional(self.db.pool())
        .await?;
        row.as_ref().map(analysis_from_row).transpose()
    }
    pub async fn get_by_path(&self, local_path: &str) -> Result<Option<TrackAnalysis>, CoreError> {
        let Some(hash) = self.hash_for_path(local_path).await? else {
            return Ok(None);
        };
        self.get_by_hash(&hash).await
    }
    pub async fn list_for_paths<S: AsRef<str>>(
        &self,
        paths: &[S],
    ) -> Result<Vec<TrackAnalysis>, CoreError> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for path in paths {
            if let Some(analysis) = self.get_by_path(path.as_ref()).await?
                && seen.insert(analysis.file_hash.clone())
            {
                out.push(analysis);
            }
        }
        Ok(out)
    }
    async fn hash_for_path(&self, local_path: &str) -> Result<Option<String>, CoreError> {
        let hash: Option<String> =
            sqlx::query_scalar("SELECT file_hash FROM track_files WHERE local_path = ?")
                .bind(local_path)
                .fetch_optional(self.db.pool())
                .await?;
        Ok(hash)
    }
    pub async fn save_analysis(
        &self,
        file_hash: &str,
        bpm: Option<f64>,
        source: Option<&str>,
        confidence: Option<f64>,
    ) -> Result<(), CoreError> {
        let file_hash = file_hash.trim();
        if file_hash.is_empty() {
            return Err(CoreError::InvalidInput("file hash is required".to_owned()));
        }
        validate_analysis(bpm, confidence)?;
        sqlx::query(
            "INSERT INTO track_analysis \
             (file_hash, bpm, bpm_source, bpm_confidence, updated_at) VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(file_hash) DO UPDATE SET bpm = excluded.bpm, \
             bpm_source = excluded.bpm_source, bpm_confidence = excluded.bpm_confidence, \
             updated_at = excluded.updated_at",
        )
        .bind(file_hash)
        .bind(bpm)
        .bind(clean_ref(source))
        .bind(confidence)
        .bind(now_seconds())
        .execute(self.db.pool())
        .await?;
        Ok(())
    }
    pub async fn save_key_analysis(
        &self,
        file_hash: &str,
        key_name: Option<&str>,
        key_camelot: Option<&str>,
        source: Option<&str>,
        confidence: Option<f64>,
    ) -> Result<(), CoreError> {
        let file_hash = file_hash.trim();
        if file_hash.is_empty() {
            return Err(CoreError::InvalidInput("file hash is required".to_owned()));
        }
        validate_analysis(None, confidence)?;
        sqlx::query(
            "INSERT INTO track_analysis \
             (file_hash, key_name, key_camelot, key_source, key_confidence, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?) \
             ON CONFLICT(file_hash) DO UPDATE SET key_name = excluded.key_name, \
             key_camelot = excluded.key_camelot, key_source = excluded.key_source, \
             key_confidence = excluded.key_confidence, updated_at = excluded.updated_at",
        )
        .bind(file_hash)
        .bind(clean_ref(key_name))
        .bind(clean_ref(key_camelot))
        .bind(clean_ref(source))
        .bind(confidence)
        .bind(now_seconds())
        .execute(self.db.pool())
        .await?;
        Ok(())
    }
    pub async fn record_file_hash(
        &self,
        local_path: &str,
        file_hash: &str,
        size: u64,
        mtime: i64,
    ) -> Result<(), CoreError> {
        if local_path.trim().is_empty() || file_hash.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "local path and file hash are required".to_owned(),
            ));
        }
        let size = i64::try_from(size)
            .map_err(|_| CoreError::InvalidInput("file size is too large".to_owned()))?;
        sqlx::query(
            "INSERT INTO track_files (local_path, file_hash, size, mtime, updated_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(local_path) DO UPDATE SET file_hash = excluded.file_hash, \
             size = excluded.size, mtime = excluded.mtime, updated_at = excluded.updated_at",
        )
        .bind(local_path)
        .bind(file_hash)
        .bind(size)
        .bind(mtime)
        .bind(now_seconds())
        .execute(self.db.pool())
        .await?;
        Ok(())
    }
    pub async fn mark_attempted(&self, file_hash: &str) -> Result<(), CoreError> {
        let file_hash = file_hash.trim();
        if file_hash.is_empty() {
            return Err(CoreError::InvalidInput("file hash is required".to_owned()));
        }
        sqlx::query("INSERT OR IGNORE INTO track_analysis (file_hash, updated_at) VALUES (?, ?)")
            .bind(file_hash)
            .bind(now_seconds())
            .execute(self.db.pool())
            .await?;
        Ok(())
    }
    pub async fn set_manual(
        &self,
        local_path: &str,
        bpm: Option<f64>,
        key_name: Option<String>,
        key_camelot: Option<String>,
    ) -> Result<TrackAnalysis, CoreError> {
        validate_analysis(bpm, None)?;
        if local_path.trim().is_empty() {
            return Err(CoreError::InvalidInput("local path is required".to_owned()));
        }
        let file_hash = match self.hash_for_path(local_path).await? {
            Some(hash) => hash,
            None => self.record_hash_from_disk(local_path).await?,
        };
        let existing = self.get_by_hash(&file_hash).await?;
        let mut next_bpm = existing.as_ref().and_then(|row| row.bpm);
        let mut next_bpm_source = existing.as_ref().and_then(|row| row.bpm_source.clone());
        let mut next_bpm_confidence = existing.as_ref().and_then(|row| row.bpm_confidence);
        let mut next_key_name = existing.as_ref().and_then(|row| row.key_name.clone());
        let mut next_key_camelot = existing.as_ref().and_then(|row| row.key_camelot.clone());
        let mut next_key_source = existing.as_ref().and_then(|row| row.key_source.clone());
        let mut next_key_confidence = existing.as_ref().and_then(|row| row.key_confidence);
        if let Some(value) = bpm {
            next_bpm = Some(value);
            next_bpm_source = Some(BPM_SOURCE_MANUAL.to_owned());
            next_bpm_confidence = Some(BPM_CONFIDENCE_MANUAL);
        }
        let key_touched = key_name.is_some() || key_camelot.is_some();
        if key_name.is_some() {
            next_key_name = clean_owned(key_name);
        }
        if key_camelot.is_some() {
            next_key_camelot = clean_owned(key_camelot);
        }
        if key_touched {
            next_key_source = Some(KEY_SOURCE_MANUAL.to_owned());
            next_key_confidence = Some(BPM_CONFIDENCE_MANUAL);
        }
        sqlx::query(
            "INSERT INTO track_analysis \
             (file_hash, bpm, bpm_source, bpm_confidence, key_name, key_camelot, \
              key_source, key_confidence, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(file_hash) DO UPDATE SET bpm = excluded.bpm, \
             bpm_source = excluded.bpm_source, bpm_confidence = excluded.bpm_confidence, \
             key_name = excluded.key_name, key_camelot = excluded.key_camelot, \
             key_source = excluded.key_source, key_confidence = excluded.key_confidence, \
             updated_at = excluded.updated_at",
        )
        .bind(&file_hash)
        .bind(next_bpm)
        .bind(next_bpm_source)
        .bind(next_bpm_confidence)
        .bind(next_key_name)
        .bind(next_key_camelot)
        .bind(next_key_source)
        .bind(next_key_confidence)
        .bind(now_seconds())
        .execute(self.db.pool())
        .await?;
        self.get_by_hash(&file_hash)
            .await?
            .ok_or_else(|| CoreError::NotFound("track analysis".to_owned()))
    }
    async fn record_hash_from_disk(&self, local_path: &str) -> Result<String, CoreError> {
        let path = Path::new(local_path);
        let metadata = match tokio::fs::metadata(path).await {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(CoreError::NotFound("local file".to_owned()));
            }
            Err(err) => return Err(CoreError::Io(err)),
        };
        if !metadata.is_file() {
            return Err(CoreError::NotFound("local file".to_owned()));
        }
        let mtime = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64);
        let hash = file_hash(path).await?;
        self.record_file_hash(local_path, &hash, metadata.len(), mtime)
            .await?;
        Ok(hash)
    }
    pub async fn pending_shared_files(&self, limit: usize) -> Result<Vec<String>, CoreError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(
            "SELECT sf.local_path FROM shared_files sf \
             LEFT JOIN track_files tf ON tf.local_path = sf.local_path \
             LEFT JOIN track_analysis ta ON ta.file_hash = tf.file_hash \
             WHERE tf.local_path IS NULL OR tf.size != sf.size OR tf.mtime != sf.mtime \
             OR ta.file_hash IS NULL ORDER BY sf.path ASC",
        )
        .fetch_all(self.db.pool())
        .await?;
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for row in rows {
            if out.len() >= limit {
                break;
            }
            let path: String = row.try_get("local_path")?;
            if !seen.insert(path.clone()) || !crate::shares::is_analyzable_path(&path) {
                continue;
            }
            let Ok(metadata) = tokio::fs::metadata(&path).await else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            out.push(path);
        }
        Ok(out)
    }
}
