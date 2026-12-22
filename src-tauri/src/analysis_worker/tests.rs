use super::*;
use crateseek_audio::DetectedKey;

fn local_analysis(bpm: Option<f64>, key: Option<(&str, &str)>) -> AudioAnalysis {
    AudioAnalysis {
        bpm,
        bpm_confidence: 0.75,
        key: key.map(|(musical, camelot)| DetectedKey {
            musical: musical.to_owned(),
            camelot: camelot.to_owned(),
        }),
        key_confidence: 0.5,
    }
}

#[test]
fn decision_helpers_choose_tag_then_provider_then_analysis() {
    assert!(!should_lookup_provider(Some(120.0)));
    assert!(should_lookup_provider(None));
    assert!(should_lookup_provider(Some(0.0)));
    assert!(!should_analyze_local(Some(120.0), None, true));
    assert!(!should_analyze_local(None, Some(124.0), true));
    assert!(should_analyze_local(None, Some(124.0), false));
    assert!(should_analyze_local(None, None, true));
    assert!(should_analyze_local(Some(0.0), None, true));
    let local = local_analysis(Some(100.0), Some(("A minor", "8A")));
    assert_eq!(
        resolve_bpm_choice(Some(120.0), Some(124.0), Some(&local)),
        (Some(120.0), Some("tag".into()), Some(1.0))
    );
    assert_eq!(
        resolve_bpm_choice(None, Some(124.0), Some(&local)),
        (Some(124.0), Some("provider".into()), Some(0.9))
    );
    assert_eq!(
        resolve_bpm_choice(None, None, Some(&local)),
        (Some(100.0), Some("analysis".into()), Some(0.75))
    );
    assert_eq!(
        resolve_bpm_choice(Some(f64::NAN), None, Some(&local)),
        (Some(100.0), Some("analysis".into()), Some(0.75))
    );
    assert_eq!(resolve_bpm_choice(None, None, None), (None, None, None));
}

#[test]
fn key_choice_prefers_tag_and_falls_back_to_local_analysis() {
    let local = local_analysis(Some(100.0), Some(("A minor", "8A")));
    assert_eq!(
        resolve_key_choice(Some(("C major".into(), "8B".into())), Some(&local)),
        (
            Some("C major".into()),
            Some("8B".into()),
            Some("tag"),
            Some(1.0)
        )
    );
    assert_eq!(
        resolve_key_choice(None, Some(&local)),
        (
            Some("A minor".into()),
            Some("8A".into()),
            Some("analysis"),
            Some(0.5)
        )
    );
    assert_eq!(resolve_key_choice(None, None), (None, None, None, None));
}

#[tokio::test]
async fn empty_outcome_marks_attempted_without_spamming_pending() {
    use crateseek_core::{Database, Engine, MemoryPasswordStore};
    let engine = Arc::new(Mutex::new(
        Engine::new(
            Database::in_memory().await.expect("db"),
            Arc::new(MemoryPasswordStore::available()),
        )
        .await
        .expect("engine"),
    ));
    let (tx, _rx) = mpsc::channel(4);
    let cancel = AtomicBool::new(false);
    let outcome = AnalyzedFile {
        file_hash: "failed-hash".into(),
        size: 10,
        mtime: 20,
        bpm: None,
        bpm_source: None,
        bpm_confidence: None,
        key_name: None,
        key_camelot: None,
        key_source: None,
        key_confidence: None,
    };
    save_outcome(&engine, &tx, "Music/broken.mp3", outcome, &cancel)
        .await
        .expect("save attempted");
    let guard = engine.lock().await;
    let analysis = guard.analysis();
    let stored = analysis
        .get_by_hash("failed-hash")
        .await
        .expect("lookup")
        .expect("row");
    assert!(stored.bpm.is_none());
    assert!(stored.key_name.is_none());
    drop(guard);
}

#[tokio::test]
async fn canceled_outcome_is_skipped_before_save() {
    use crateseek_core::{Database, Engine, MemoryPasswordStore};
    let engine = Arc::new(Mutex::new(
        Engine::new(
            Database::in_memory().await.expect("db"),
            Arc::new(MemoryPasswordStore::available()),
        )
        .await
        .expect("engine"),
    ));
    let (tx, mut rx) = mpsc::channel(4);
    let cancel = AtomicBool::new(true);
    let outcome = AnalyzedFile {
        file_hash: "hash".into(),
        size: 10,
        mtime: 20,
        bpm: Some(120.0),
        bpm_source: Some(BPM_SOURCE_TAG.to_owned()),
        bpm_confidence: Some(1.0),
        key_name: Some("C major".into()),
        key_camelot: Some("8B".into()),
        key_source: Some(BPM_SOURCE_TAG),
        key_confidence: Some(1.0),
    };
    save_outcome(&engine, &tx, "Music/track.flac", outcome, &cancel)
        .await
        .expect("skip save");
    let guard = engine.lock().await;
    assert!(
        guard
            .analysis()
            .get_by_hash("hash")
            .await
            .expect("lookup")
            .is_none()
    );
    drop(guard);
    assert!(rx.try_recv().is_err());
}
