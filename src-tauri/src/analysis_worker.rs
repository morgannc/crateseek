use crate::dto::BackendEvent;
use crate::phase5_commands::shared_analysis_list;
use crateseek_audio::{AudioAnalysis, analyze_file_cancellable};
use crateseek_core::{
    BPM_CONFIDENCE_TAG, BPM_SOURCE_ANALYSIS, BPM_SOURCE_TAG, Engine, KEY_SOURCE_MANUAL,
    TrackAnalysis, resolve_bpm,
};
use crateseek_metadata::{MetadataService, TrackQuery, parse_filename};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};
use tokio::sync::{Mutex, mpsc};

const POLL_INTERVAL: Duration = Duration::from_millis(500);
const FILE_YIELD: Duration = Duration::from_millis(100);
const PROVIDER_TIMEOUT: Duration = Duration::from_secs(3);

type BpmChoice = (Option<f64>, Option<String>, Option<f64>);
type KeyChoice = (
    Option<String>,
    Option<String>,
    Option<&'static str>,
    Option<f64>,
);

struct AnalyzedFile {
    file_hash: String,
    size: u64,
    mtime: i64,
    bpm: Option<f64>,
    bpm_source: Option<String>,
    bpm_confidence: Option<f64>,
    key_name: Option<String>,
    key_camelot: Option<String>,
    key_source: Option<&'static str>,
    key_confidence: Option<f64>,
}

fn is_canceled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Relaxed)
}

fn mtime_seconds(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn should_lookup_provider(tag_bpm: Option<f64>) -> bool {
    resolve_bpm(tag_bpm, None, None).is_none()
}

fn should_analyze_local(
    tag_bpm: Option<f64>,
    provider_bpm: Option<f64>,
    has_tag_key: bool,
) -> bool {
    resolve_bpm(tag_bpm, provider_bpm, None).is_none() || !has_tag_key
}

fn resolve_bpm_choice(
    tag_bpm: Option<f64>,
    provider_bpm: Option<f64>,
    local: Option<&AudioAnalysis>,
) -> BpmChoice {
    if let Some(resolution) = resolve_bpm(tag_bpm, provider_bpm, None) {
        return (
            Some(resolution.bpm),
            Some(resolution.source),
            Some(resolution.confidence),
        );
    }
    let Some(analysis) = local else {
        return (None, None, None);
    };
    let track = TrackAnalysis {
        file_hash: String::new(),
        bpm: analysis.bpm,
        bpm_source: None,
        bpm_confidence: Some(f64::from(analysis.bpm_confidence).clamp(0.0, 1.0)),
        key_name: None,
        key_camelot: None,
        key_source: None,
        key_confidence: None,
        updated_at: 0,
    };
    match resolve_bpm(None, None, Some(&track)) {
        Some(resolution) => (
            Some(resolution.bpm),
            Some(resolution.source),
            Some(resolution.confidence),
        ),
        None => (None, None, None),
    }
}

fn resolve_key_choice(
    tag_key: Option<(String, String)>,
    local: Option<&AudioAnalysis>,
) -> KeyChoice {
    if let Some((name, camelot)) = tag_key {
        return (
            Some(name),
            Some(camelot),
            Some(BPM_SOURCE_TAG),
            Some(BPM_CONFIDENCE_TAG),
        );
    }
    if let Some(analysis) = local
        && let Some(key) = analysis.key.as_ref()
    {
        return (
            Some(key.musical.clone()),
            Some(key.camelot.clone()),
            Some(BPM_SOURCE_ANALYSIS),
            Some(f64::from(analysis.key_confidence).clamp(0.0, 1.0)),
        );
    }
    (None, None, None, None)
}

async fn lookup_provider_bpm(service: &MetadataService, path: &Path) -> Option<f64> {
    let filename = path.file_name()?.to_string_lossy();
    let parsed = parse_filename(&filename);
    if parsed.title.trim().is_empty() {
        return None;
    }
    let query = TrackQuery {
        artist: parsed.artist,
        title: parsed.title,
        album: parsed.album,
        duration_secs: None,
        isrc: None,
    };
    let matched = service.match_track(&query).await?;
    service
        .provider_bpm(&matched.candidate.provider, &matched.candidate.track_id)
        .await
        .ok()
        .flatten()
}

fn analyze_blocking(
    path: PathBuf,
    runtime: &tokio::runtime::Handle,
    service: &MetadataService,
    cancel: &AtomicBool,
) -> Result<Option<AnalyzedFile>, String> {
    if is_canceled(cancel) {
        return Ok(None);
    }
    let metadata = std::fs::metadata(&path).map_err(|err| format!("metadata failed: {err}"))?;
    if !metadata.is_file() {
        return Err("local file is not a regular file".to_owned());
    }
    let file_hash = runtime
        .block_on(crateseek_core::file_hash(&path))
        .map_err(|err| format!("hash failed: {err}"))?;
    if is_canceled(cancel) {
        return Ok(None);
    }
    let probe = crateseek_audio::probe_audio(&path);
    let tag_bpm = probe
        .bpm
        .filter(|bpm| bpm.is_finite() && (20.0..=400.0).contains(bpm));
    let tag_key = probe.key.as_deref().and_then(|raw| {
        let normalized = crateseek_audio::normalize_musical_key(raw)?;
        let camelot = crateseek_audio::camelot_notation(&normalized)?;
        Some((normalized, camelot))
    });
    let provider_bpm = if should_lookup_provider(tag_bpm) {
        runtime.block_on(async {
            tokio::time::timeout(PROVIDER_TIMEOUT, lookup_provider_bpm(service, &path))
                .await
                .ok()
                .flatten()
        })
    } else {
        None
    };
    if is_canceled(cancel) {
        return Ok(None);
    }
    let mut detected = None;
    if should_analyze_local(tag_bpm, provider_bpm, tag_key.is_some()) {
        match analyze_file_cancellable(&path, cancel) {
            Ok(Some(analysis)) => detected = Some(analysis),
            Ok(None) => return Ok(None),
            Err(err) => tracing::warn!(%err, "audio analysis failed"),
        }
    }
    if is_canceled(cancel) {
        return Ok(None);
    }
    let (bpm, bpm_source, bpm_confidence) =
        resolve_bpm_choice(tag_bpm, provider_bpm, detected.as_ref());
    let (key_name, key_camelot, key_source, key_confidence) =
        resolve_key_choice(tag_key, detected.as_ref());
    Ok(Some(AnalyzedFile {
        file_hash,
        size: metadata.len(),
        mtime: mtime_seconds(&metadata),
        bpm,
        bpm_source,
        bpm_confidence,
        key_name,
        key_camelot,
        key_source,
        key_confidence,
    }))
}

async fn save_outcome(
    engine: &Arc<Mutex<Engine>>,
    event_tx: &mpsc::Sender<BackendEvent>,
    local_path: &str,
    outcome: AnalyzedFile,
    cancel: &AtomicBool,
) -> Result<(), crateseek_core::CoreError> {
    if is_canceled(cancel) {
        return Ok(());
    }
    let guard = engine.lock().await;
    if is_canceled(cancel) {
        return Ok(());
    }
    let analysis = guard.analysis();
    let existing = analysis.get_by_hash(&outcome.file_hash).await?;
    analysis
        .record_file_hash(local_path, &outcome.file_hash, outcome.size, outcome.mtime)
        .await?;
    analysis.mark_attempted(&outcome.file_hash).await?;
    let manual_bpm = existing.as_ref().and_then(|row| row.bpm_source.as_deref())
        == Some(crateseek_core::BPM_SOURCE_MANUAL);
    let manual_key =
        existing.as_ref().and_then(|row| row.key_source.as_deref()) == Some(KEY_SOURCE_MANUAL);
    if !manual_bpm && let Some(bpm) = outcome.bpm {
        analysis
            .save_analysis(
                &outcome.file_hash,
                Some(bpm),
                outcome.bpm_source.as_deref(),
                outcome.bpm_confidence,
            )
            .await?;
    }
    if !manual_key && outcome.key_name.is_some() {
        analysis
            .save_key_analysis(
                &outcome.file_hash,
                outcome.key_name.as_deref(),
                outcome.key_camelot.as_deref(),
                outcome.key_source,
                outcome.key_confidence,
            )
            .await?;
    }
    let list = shared_analysis_list(&guard).await.ok();
    drop(guard);
    if let Some(list) = list {
        let _ = event_tx.send(BackendEvent::analysis_updated(list)).await;
    }
    Ok(())
}

async fn run_worker(
    engine: Arc<Mutex<Engine>>,
    metadata: Arc<MetadataService>,
    event_tx: mpsc::Sender<BackendEvent>,
    cancel: Arc<AtomicBool>,
) {
    loop {
        if event_tx.is_closed() {
            break;
        }
        tokio::time::sleep(POLL_INTERVAL).await;
        if event_tx.is_closed() {
            break;
        }
        if is_canceled(&cancel) {
            continue;
        }
        let path = {
            let guard = engine.lock().await;
            match guard.analysis().pending_shared_files(1).await {
                Ok(mut paths) => paths.pop(),
                Err(error) => {
                    tracing::warn!(%error, "analysis pending scan failed");
                    None
                }
            }
        };
        let Some(path) = path else {
            continue;
        };
        if is_canceled(&cancel) {
            continue;
        }
        let blocking_path = PathBuf::from(&path);
        let runtime = tokio::runtime::Handle::current();
        let task_cancel = Arc::clone(&cancel);
        let task_metadata = Arc::clone(&metadata);
        let result = tokio::task::spawn_blocking(move || {
            analyze_blocking(blocking_path, &runtime, &task_metadata, &task_cancel)
        })
        .await;
        let outcome = match result {
            Ok(Ok(Some(outcome))) => outcome,
            Ok(Ok(None)) => continue,
            Ok(Err(error)) => {
                tracing::warn!(%error, "audio analysis failed");
                continue;
            }
            Err(error) => {
                tracing::warn!(%error, "audio analysis task failed");
                continue;
            }
        };
        if is_canceled(&cancel) {
            continue;
        }
        if let Err(error) = save_outcome(&engine, &event_tx, &path, outcome, &cancel).await {
            tracing::warn!(%error, "analysis save failed");
        }
        tokio::time::sleep(FILE_YIELD).await;
    }
}

pub fn spawn(
    engine: Arc<Mutex<Engine>>,
    metadata: Arc<MetadataService>,
    event_tx: mpsc::Sender<BackendEvent>,
    cancel: Arc<AtomicBool>,
) {
    tauri::async_runtime::spawn(async move {
        run_worker(engine, metadata, event_tx, cancel).await;
    });
}

#[cfg(test)]
mod tests;
