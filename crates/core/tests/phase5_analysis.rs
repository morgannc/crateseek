use crateseek_core::{
    AnalysisStore, BPM_CONFIDENCE_ANALYSIS, BPM_CONFIDENCE_MANUAL, BPM_CONFIDENCE_PROVIDER,
    BPM_CONFIDENCE_TAG, BPM_SOURCE_ANALYSIS, BPM_SOURCE_MANUAL, BPM_SOURCE_PROVIDER,
    BPM_SOURCE_TAG, CoreError, Database, Engine, MemoryPasswordStore, SharedFileRow, TrackAnalysis,
    resolve_bpm,
};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::Arc;

fn shared_row(path: &str, local_path: &str, size: i64, mtime: i64) -> SharedFileRow {
    SharedFileRow {
        path: path.to_owned(),
        local_path: local_path.to_owned(),
        folder: "Music".to_owned(),
        size,
        mtime,
        format: Some("mp3".to_owned()),
        bitrate: Some(320),
        duration: Some(200),
        title: None,
        artist: None,
        album: None,
        updated_at: 1,
    }
}

fn expected_hash(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    format!("{:x}", hasher.finalize())
}

async fn write_file(path: &Path, data: &[u8]) {
    tokio::fs::write(path, data).await.expect("write file");
}

#[tokio::test]
async fn file_hash_streams_and_mapping_caches_analysis_by_hash() {
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("track.flac");
    let path2 = temp.path().join("copy.flac");
    let data = vec![42u8; 200_000];
    write_file(&path, &data).await;
    write_file(&path2, &data).await;
    let db = Database::in_memory().await.expect("db");
    let store = AnalysisStore::new(db);
    let hash = store.file_hash(&path).await.expect("hash");
    assert_eq!(hash, expected_hash(&data));
    assert_eq!(
        crateseek_core::file_hash(&path).await.expect("free hash"),
        hash
    );
    let first = path.to_string_lossy().to_string();
    let second = path2.to_string_lossy().to_string();
    assert!(store.get_by_path(&first).await.expect("empty").is_none());
    store
        .record_file_hash(&first, &hash, data.len() as u64, 1_000)
        .await
        .expect("record first");
    store
        .record_file_hash(&second, &hash, data.len() as u64, 1_001)
        .await
        .expect("record second");
    assert!(store.get_by_path(&first).await.expect("unmapped").is_none());
    store
        .save_analysis(&hash, Some(124.5), Some(BPM_SOURCE_ANALYSIS), Some(0.8))
        .await
        .expect("save");
    let cached = store
        .get_by_path(&first)
        .await
        .expect("cached")
        .expect("analysis");
    assert_eq!(cached.file_hash, hash);
    assert_eq!(cached.bpm, Some(124.5));
    assert_eq!(cached.bpm_source.as_deref(), Some(BPM_SOURCE_ANALYSIS));
    assert_eq!(cached.bpm_confidence, Some(0.8));
    let shared = store
        .get_by_hash(&hash)
        .await
        .expect("get hash")
        .expect("row");
    assert_eq!(shared, cached);
    assert_eq!(
        store.get_by_path(&second).await.expect("path2"),
        Some(cached.clone())
    );
    let listed = store
        .list_for_paths(&[first.clone(), second.clone(), "missing".to_owned()])
        .await
        .expect("list");
    assert_eq!(listed, vec![cached]);
    assert!(matches!(
        store.save_analysis(" ", Some(120.0), None, None).await,
        Err(CoreError::InvalidInput(_))
    ));
    assert!(matches!(
        store.save_analysis(&hash, Some(0.0), None, None).await,
        Err(CoreError::InvalidInput(_))
    ));
    assert!(matches!(
        store
            .save_analysis(&hash, Some(120.0), None, Some(1.5))
            .await,
        Err(CoreError::InvalidInput(_))
    ));
    store
        .record_file_hash(&first, &hash, 123, 2_000)
        .await
        .expect("update mapping");
}

#[tokio::test]
async fn manual_override_preserves_untouched_fields_and_sets_confidence() {
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("track.mp3");
    write_file(&path, b"data").await;
    let local = path.to_string_lossy().to_string();
    let db = Database::in_memory().await.expect("db");
    let store = AnalysisStore::new(db);
    let hash = store.file_hash(&path).await.expect("hash");
    store
        .record_file_hash(&local, &hash, 4, 10)
        .await
        .expect("record");
    store
        .save_analysis(&hash, Some(120.0), Some(BPM_SOURCE_ANALYSIS), Some(0.8))
        .await
        .expect("bpm");
    store
        .save_key_analysis(
            &hash,
            Some("A minor"),
            Some("8A"),
            Some("analysis"),
            Some(0.7),
        )
        .await
        .expect("key");
    let updated = store
        .set_manual(&local, Some(128.0), None, None)
        .await
        .expect("manual bpm");
    assert_eq!(updated.bpm, Some(128.0));
    assert_eq!(updated.bpm_source.as_deref(), Some(BPM_SOURCE_MANUAL));
    assert_eq!(updated.bpm_confidence, Some(BPM_CONFIDENCE_MANUAL));
    assert_eq!(updated.key_name.as_deref(), Some("A minor"));
    assert_eq!(updated.key_camelot.as_deref(), Some("8A"));
    assert_eq!(updated.key_source.as_deref(), Some("analysis"));
    assert_eq!(updated.key_confidence, Some(0.7));

    let key_only = store
        .set_manual(
            &local,
            None,
            Some("C major".to_owned()),
            Some("8B".to_owned()),
        )
        .await
        .expect("manual key");
    assert_eq!(key_only.bpm, Some(128.0));
    assert_eq!(key_only.bpm_source.as_deref(), Some(BPM_SOURCE_MANUAL));
    assert_eq!(key_only.bpm_confidence, Some(BPM_CONFIDENCE_MANUAL));
    assert_eq!(key_only.key_name.as_deref(), Some("C major"));
    assert_eq!(key_only.key_camelot.as_deref(), Some("8B"));
    assert_eq!(key_only.key_source.as_deref(), Some("manual"));
    assert_eq!(key_only.key_confidence, Some(BPM_CONFIDENCE_MANUAL));

    assert!(matches!(
        store.set_manual(&local, Some(-1.0), None, None).await,
        Err(CoreError::InvalidInput(_))
    ));
    assert!(matches!(
        store.set_manual("unknown", Some(120.0), None, None).await,
        Err(CoreError::NotFound(_))
    ));
}

#[tokio::test]
async fn manual_correction_works_for_never_analyzed_file() {
    let temp = tempfile::tempdir().expect("temp");
    let path = temp.path().join("fresh.mp3");
    let data = b"fresh track data";
    write_file(&path, data).await;
    let local = path.to_string_lossy().to_string();
    let db = Database::in_memory().await.expect("db");
    let store = AnalysisStore::new(db.clone());
    assert!(store.get_by_path(&local).await.expect("before").is_none());
    let updated = store
        .set_manual(
            &local,
            Some(124.0),
            Some("A minor".to_owned()),
            Some("8A".to_owned()),
        )
        .await
        .expect("manual");
    assert_eq!(updated.file_hash, expected_hash(data));
    assert_eq!(updated.bpm, Some(124.0));
    assert_eq!(updated.bpm_source.as_deref(), Some(BPM_SOURCE_MANUAL));
    assert_eq!(updated.bpm_confidence, Some(BPM_CONFIDENCE_MANUAL));
    assert_eq!(updated.key_name.as_deref(), Some("A minor"));
    assert_eq!(updated.key_camelot.as_deref(), Some("8A"));
    assert_eq!(updated.key_source.as_deref(), Some("manual"));
    assert_eq!(updated.key_confidence, Some(BPM_CONFIDENCE_MANUAL));
    assert_eq!(
        store.get_by_path(&local).await.expect("after"),
        Some(updated)
    );
    let stored: (i64, i64) =
        sqlx::query_as("SELECT size, mtime FROM track_files WHERE local_path = ?")
            .bind(&local)
            .fetch_one(db.pool())
            .await
            .expect("mapping");
    assert_eq!(stored.0, i64::try_from(data.len()).expect("len"));
    assert!(stored.1 > 0);
    assert!(matches!(
        store.set_manual(&local, Some(f64::NAN), None, None).await,
        Err(CoreError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn pending_detection_excludes_partial_and_non_files_and_handles_stale_mappings() {
    let temp = tempfile::tempdir().expect("temp");
    let pending_unmapped = temp.path().join("A-unmapped.mp3");
    let pending_unanalyzed = temp.path().join("B-unanalyzed.mp3");
    let pending_stale = temp.path().join("C-stale.mp3");
    let analyzed = temp.path().join("D-analyzed.mp3");
    let partial = temp.path().join("E-partial.part");
    let missing = temp.path().join("F-missing.mp3");
    let directory = temp.path().join("G-directory");
    for path in [
        &pending_unmapped,
        &pending_unanalyzed,
        &pending_stale,
        &analyzed,
        &partial,
    ] {
        write_file(path, b"abc").await;
    }
    tokio::fs::create_dir_all(&directory).await.expect("dir");
    let db = Database::in_memory().await.expect("db");
    let store = AnalysisStore::new(db.clone());
    let rows = vec![
        shared_row("1", &pending_unmapped.to_string_lossy(), 3, 10),
        shared_row("2", &pending_unanalyzed.to_string_lossy(), 3, 10),
        shared_row("3", &pending_stale.to_string_lossy(), 99, 99),
        shared_row("4", &analyzed.to_string_lossy(), 3, 10),
        shared_row("5", &partial.to_string_lossy(), 3, 10),
        shared_row("6", &missing.to_string_lossy(), 3, 10),
        shared_row("7", &directory.to_string_lossy(), 3, 10),
    ];
    db.upsert_shared_files(&rows).await.expect("shared");
    let unmapped = pending_unmapped.to_string_lossy().to_string();
    let unanalyzed = pending_unanalyzed.to_string_lossy().to_string();
    let stale = pending_stale.to_string_lossy().to_string();
    let done = analyzed.to_string_lossy().to_string();
    store
        .record_file_hash(&stale, "old-hash", 3, 10)
        .await
        .expect("stale mapping");
    store
        .save_analysis("old-hash", Some(120.0), Some("analysis"), Some(0.8))
        .await
        .expect("stale analysis");
    store
        .record_file_hash(&unanalyzed, "new-hash", 3, 10)
        .await
        .expect("unanalyzed mapping");
    store
        .record_file_hash(&done, "done-hash", 3, 10)
        .await
        .expect("done mapping");
    store
        .save_analysis("done-hash", Some(120.0), Some("analysis"), Some(0.8))
        .await
        .expect("done analysis");
    let pending = store.pending_shared_files(10).await.expect("pending");
    assert_eq!(pending, vec![unmapped.clone(), unanalyzed.clone(), stale]);
    let limited = store.pending_shared_files(2).await.expect("limited");
    assert_eq!(limited, vec![unmapped, unanalyzed]);
    assert!(
        store
            .pending_shared_files(0)
            .await
            .expect("zero")
            .is_empty()
    );
}

#[tokio::test]
async fn attempted_files_stop_pending_until_size_or_mtime_changes_and_non_audio_skipped() {
    let temp = tempfile::tempdir().expect("temp");
    let failed = temp.path().join("failed.mp3");
    let text = temp.path().join("notes.txt");
    let hidden = temp.path().join(".hidden.mp3");
    let sidecar = temp.path().join("sample.mp3:Zone.Identifier");
    for path in [&failed, &text, &hidden, &sidecar] {
        write_file(path, b"abc").await;
    }
    let db = Database::in_memory().await.expect("db");
    let store = AnalysisStore::new(db.clone());
    let failed_str = failed.to_string_lossy().to_string();
    let rows = vec![
        shared_row("1", &failed_str, 3, 10),
        shared_row("2", &text.to_string_lossy(), 3, 10),
        shared_row("3", &hidden.to_string_lossy(), 3, 10),
        shared_row("4", &sidecar.to_string_lossy(), 3, 10),
    ];
    db.upsert_shared_files(&rows).await.expect("shared");
    assert_eq!(
        store.pending_shared_files(10).await.expect("pending"),
        vec![failed_str.clone()]
    );
    store
        .record_file_hash(&failed_str, "failed-hash", 3, 10)
        .await
        .expect("hash");
    store
        .mark_attempted("failed-hash")
        .await
        .expect("mark attempted");
    let attempted = store
        .get_by_hash("failed-hash")
        .await
        .expect("get")
        .expect("row");
    assert!(attempted.bpm.is_none());
    assert!(attempted.key_name.is_none());
    assert!(
        store
            .pending_shared_files(10)
            .await
            .expect("pending after")
            .is_empty()
    );
    let changed = vec![shared_row("1", &failed_str, 4, 10)];
    db.upsert_shared_files(&changed)
        .await
        .expect("changed size");
    assert_eq!(
        store.pending_shared_files(10).await.expect("pending size"),
        vec![failed_str.clone()]
    );
    let changed_mtime = vec![shared_row("1", &failed_str, 3, 11)];
    db.upsert_shared_files(&changed_mtime)
        .await
        .expect("changed mtime");
    assert_eq!(
        store.pending_shared_files(10).await.expect("pending mtime"),
        vec![failed_str]
    );
}

fn analysis(bpm: Option<f64>, source: Option<&str>, confidence: Option<f64>) -> TrackAnalysis {
    TrackAnalysis {
        file_hash: "hash".to_owned(),
        bpm,
        bpm_source: source.map(str::to_owned),
        bpm_confidence: confidence,
        key_name: None,
        key_camelot: None,
        key_source: None,
        key_confidence: None,
        updated_at: 1,
    }
}

#[test]
fn bpm_precedence_prefers_tags_then_provider_then_analysis() {
    let local = analysis(Some(118.0), Some(BPM_SOURCE_ANALYSIS), Some(0.8));
    let tag = resolve_bpm(Some(124.0), Some(121.0), Some(&local)).expect("tag");
    assert_eq!(tag.bpm, 124.0);
    assert_eq!(tag.source, BPM_SOURCE_TAG);
    assert_eq!(tag.confidence, BPM_CONFIDENCE_TAG);
    let provider = resolve_bpm(None, Some(121.0), Some(&local)).expect("provider");
    assert_eq!(provider.bpm, 121.0);
    assert_eq!(provider.source, BPM_SOURCE_PROVIDER);
    assert_eq!(provider.confidence, BPM_CONFIDENCE_PROVIDER);
    let local_only = resolve_bpm(None, None, Some(&local)).expect("local");
    assert_eq!(local_only.bpm, 118.0);
    assert_eq!(local_only.source, BPM_SOURCE_ANALYSIS);
    assert_eq!(local_only.confidence, BPM_CONFIDENCE_ANALYSIS);
    let manual = analysis(Some(130.0), Some(BPM_SOURCE_MANUAL), Some(1.0));
    let manual_resolution = resolve_bpm(None, None, Some(&manual)).expect("manual");
    assert_eq!(manual_resolution.source, BPM_SOURCE_MANUAL);
    assert_eq!(manual_resolution.confidence, BPM_CONFIDENCE_MANUAL);
    assert!(resolve_bpm(Some(0.0), Some(f64::NAN), Some(&local)).is_some());
    assert!(resolve_bpm(Some(-1.0), Some(0.0), None).is_none());
    assert!(resolve_bpm(Some(-1.0), Some(0.0), Some(&analysis(None, None, None))).is_none());
}

#[tokio::test]
async fn engine_exposes_analysis_store() {
    let db = Database::in_memory().await.expect("db");
    let engine = Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    assert!(
        engine
            .analysis()
            .get_by_hash("missing")
            .await
            .expect("get")
            .is_none()
    );
}
