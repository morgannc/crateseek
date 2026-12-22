use crateseek_core::{CoreError, Database, SearchFilters, SearchManager, SearchResultItem};
use crateseek_protocol::{FileAttribute, FileSearchResponse, SharedFile};

fn attr(code: u32, value: u32) -> FileAttribute {
    FileAttribute { code, value }
}

fn flac_file() -> SharedFile {
    SharedFile {
        path: "Album/track.flac".to_owned(),
        size: 25_000_000,
        extension: String::new(),
        attributes: vec![attr(1, 200)],
    }
}

fn mp3_file() -> SharedFile {
    SharedFile {
        path: "Album/low.mp3".to_owned(),
        size: 1_000_000,
        extension: String::new(),
        attributes: vec![attr(0, 128)],
    }
}

fn response(public_files: Vec<SharedFile>) -> FileSearchResponse {
    FileSearchResponse {
        username: "bob".to_owned(),
        token: 7,
        public_files,
        slot_available: true,
        upload_speed: 500_000,
        queued_uploads: 3,
        unknown: 0,
        private_files: Vec::new(),
    }
}

#[tokio::test]
async fn search_maps_availability_and_filters_by_quality_score() {
    let db = Database::in_memory().await.expect("db");
    let mut manager = SearchManager::new(db.clone(), 100);
    let filters = SearchFilters {
        text: "track".to_owned(),
        min_score: Some(80),
        ..SearchFilters::default()
    };
    let tab = manager.start(filters).await.expect("start");
    manager.attach_token(tab.id, 7).await.expect("token");
    let first_response = response(vec![mp3_file(), flac_file()]);
    let delta = manager
        .add_response(7, "bob", &first_response)
        .await
        .expect("add")
        .expect("delta");
    assert_eq!(delta.added.len(), 1);
    let item = &delta.added[0];
    assert_eq!(item.path, "Album/track.flac");
    assert_eq!((item.upload_speed, item.queue_length), (500_000, 3));
    assert_eq!(item.quality_score().total, 92);

    let item_literal = SearchResultItem {
        username: "bob".to_owned(),
        path: "Album/low.mp3".to_owned(),
        size: 1_000_000,
        format: Some("mp3".to_owned()),
        bitrate: Some(128),
        duration: None,
        free_slot: true,
        upload_speed: 500_000,
        queue_length: 3,
    };
    assert_eq!(item_literal.quality_score().total, 44);

    let strict_tab = manager
        .start(SearchFilters {
            text: "track".to_owned(),
            min_score: Some(100),
            ..SearchFilters::default()
        })
        .await
        .expect("strict");
    manager.attach_token(strict_tab.id, 8).await.expect("token");
    let strict_response = FileSearchResponse {
        token: 8,
        ..response(vec![flac_file()])
    };
    assert!(
        manager
            .add_response(8, "bob", &strict_response)
            .await
            .expect("strict add")
            .is_none()
    );
}

#[tokio::test]
async fn search_filters_validate_and_persist_min_score() {
    let mut filters = SearchFilters {
        text: "track".to_owned(),
        min_score: Some(101),
        ..SearchFilters::default()
    };
    assert!(matches!(
        filters.validate(),
        Err(CoreError::InvalidInput(_))
    ));
    filters.min_score = Some(100);
    assert!(filters.validate().is_ok());
    filters.min_score = Some(0);
    assert!(filters.validate().is_ok());

    let legacy: SearchFilters = serde_json::from_str(r#"{"text":"legacy"}"#).expect("legacy json");
    assert_eq!(legacy.min_score, None);

    let db = Database::in_memory().await.expect("db");
    let mut manager = SearchManager::new(db.clone(), 100);
    let tab = manager
        .start(SearchFilters {
            text: "persist".to_owned(),
            min_score: Some(77),
            ..SearchFilters::default()
        })
        .await
        .expect("start");
    assert_eq!(tab.filters.min_score, Some(77));
    let mut history = SearchManager::new(db, 100);
    history.load_history().await.expect("history");
    let loaded = history.tab(tab.id).expect("tab");
    assert_eq!(loaded.filters.min_score, Some(77));
    assert_eq!(loaded.filters.text, "persist");
}

#[test]
fn search_filters_roundtrip_preserves_min_score() {
    let filters = SearchFilters {
        text: "roundtrip".to_owned(),
        min_score: Some(55),
        ..SearchFilters::default()
    };
    let json = serde_json::to_string(&filters).expect("serialize");
    let parsed: SearchFilters = serde_json::from_str(&json).expect("parse");
    assert_eq!(parsed, filters);
}
