use crateseek_core::{
    CoreError, Database, MemoryPasswordStore, SearchFilters, SearchManager, Settings,
    SettingsStore, build_share_folders, find_shared_file, normalize_virtual_path,
    safe_download_name, scan_shares, share_index_from_rows,
};
use crateseek_protocol::{FileAttribute, FileSearchResponse, SharedFile};
use std::io::Write;
use std::sync::Arc;

fn write_wav(path: &std::path::Path, samples: u32) {
    let data_len = samples * 2;
    let mut file = std::fs::File::create(path).expect("wav");
    file.write_all(b"RIFF").unwrap();
    file.write_all(&(36 + data_len).to_le_bytes()).unwrap();
    file.write_all(b"WAVEfmt ").unwrap();
    file.write_all(&16u32.to_le_bytes()).unwrap();
    file.write_all(&1u16.to_le_bytes()).unwrap();
    file.write_all(&1u16.to_le_bytes()).unwrap();
    file.write_all(&8000u32.to_le_bytes()).unwrap();
    file.write_all(&16000u32.to_le_bytes()).unwrap();
    file.write_all(&2u16.to_le_bytes()).unwrap();
    file.write_all(&16u16.to_le_bytes()).unwrap();
    file.write_all(b"data").unwrap();
    file.write_all(&data_len.to_le_bytes()).unwrap();
    file.write_all(&vec![0u8; data_len as usize]).unwrap();
}

#[tokio::test]
async fn incremental_scan_indexes_metadata_and_removes_deleted() {
    let db = Database::in_memory().await.expect("db");
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(root.join("Album")).unwrap();
    let wav = root.join("Album/tone.wav");
    write_wav(&wav, 8000);
    let other = root.join("Album/notes.txt");
    std::fs::write(&other, b"hello").unwrap();

    let first = scan_shares(&db, std::slice::from_ref(&root))
        .await
        .expect("scan");
    assert_eq!(first.added, 2);
    assert_eq!(first.total, 2);
    let rows = db.list_shared_files().await.expect("rows");
    assert_eq!(rows.len(), 2);
    let wav_row = rows
        .iter()
        .find(|row| row.path.ends_with("tone.wav"))
        .expect("wav row");
    assert_eq!(wav_row.path, "share\\Album\\tone.wav");
    assert_eq!(wav_row.folder, "share\\Album");
    assert_eq!(wav_row.format.as_deref(), Some("wav"));
    assert_eq!(wav_row.duration, Some(1));
    assert!(wav_row.bitrate.is_some());
    assert!(wav_row.title.is_none());

    let second = scan_shares(&db, std::slice::from_ref(&root))
        .await
        .expect("scan2");
    assert_eq!(second.unchanged, 2);
    assert_eq!(second.added, 0);
    assert_eq!(second.updated, 0);

    std::fs::write(&other, b"changed content").unwrap();
    std::fs::remove_file(&wav).unwrap();
    let third = scan_shares(&db, std::slice::from_ref(&root))
        .await
        .expect("scan3");
    assert_eq!(third.updated, 1);
    assert_eq!(third.removed, 1);
    let rows = db.list_shared_files().await.expect("rows");
    assert_eq!(rows.len(), 1);
    assert!(rows[0].path.ends_with("notes.txt"));

    let index = share_index_from_rows(&rows);
    assert_eq!(build_share_folders(&rows).len(), 1);
    assert!(index.search("notes").len() == 1);
}

#[tokio::test]
async fn scan_skips_hidden_and_windows_sidecar_files_and_avoids_bad_probes() {
    let db = Database::in_memory().await.expect("db");
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("sample.mp3"), b"not really audio").unwrap();
    std::fs::write(root.join("sample.mp3:Zone.Identifier"), b"[ZoneTransfer]").unwrap();
    std::fs::write(root.join(".hidden"), b"hidden").unwrap();
    std::fs::write(root.join("desktop.ini"), b"ini").unwrap();
    std::fs::write(root.join("Thumbs.db"), b"db").unwrap();
    std::fs::write(root.join("notes.TXT"), b"hello").unwrap();
    let report = scan_shares(&db, std::slice::from_ref(&root))
        .await
        .expect("scan");
    assert_eq!(report.total, 2);
    let rows = db.list_shared_files().await.expect("rows");
    let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().any(|path| path.ends_with("sample.mp3")));
    let notes = rows
        .iter()
        .find(|row| row.path.ends_with("notes.TXT"))
        .expect("notes row");
    assert_eq!(notes.format.as_deref(), Some("txt"));
    assert!(notes.duration.is_none());
    assert!(notes.bitrate.is_none());
    assert!(notes.title.is_none());
    assert!(notes.artist.is_none());
    assert!(notes.album.is_none());
    assert!(!rows.iter().any(|row| row.path.contains(".hidden")));
    assert!(!rows.iter().any(|row| row.path.contains(':')));
    assert!(!rows.iter().any(|row| row.path.ends_with("desktop.ini")));
    assert!(!rows.iter().any(|row| row.path.ends_with("Thumbs.db")));
}

#[tokio::test]
async fn share_paths_reject_traversal_and_sanitize_downloads() {
    let db = Database::in_memory().await.expect("db");
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("song.mp3"), b"abc").unwrap();
    scan_shares(&db, std::slice::from_ref(&root))
        .await
        .expect("scan");
    let rows = db.list_shared_files().await.expect("rows");
    assert!(find_shared_file(&rows, "share\\song.mp3").is_some());
    assert!(find_shared_file(&rows, "share/song.mp3").is_some());
    for bad in [
        "../song.mp3",
        "..\\song.mp3",
        "share\\..\\song.mp3",
        "/etc/passwd",
        "\\etc\\passwd",
        "share\\\\song.mp3",
        "share\\.\\song.mp3",
        "share\\song.mp3\0x",
        "",
    ] {
        assert!(normalize_virtual_path(bad).is_none(), "accepted {bad:?}");
        assert!(find_shared_file(&rows, bad).is_none(), "found {bad:?}");
    }
    assert_eq!(safe_download_name("Music\\Album\\track.mp3"), "track.mp3");
    assert_eq!(safe_download_name("../../evil.sh"), "evil.sh");
    assert_eq!(safe_download_name(".."), "download");
}

#[tokio::test]
async fn settings_persist_and_password_store_fallback() {
    let db = Database::in_memory().await.expect("db");
    let store = SettingsStore::new(db.clone(), Arc::new(MemoryPasswordStore::available()));
    let settings = Settings {
        username: "alice".to_owned(),
        listen_port: 2234,
        download_dir: std::path::PathBuf::from("/tmp/downloads"),
        share_folders: vec![std::path::PathBuf::from("/tmp/shares")],
        upload_slots: 3,
        upload_speed_limit_kbps: Some(500),
        max_search_results: 1234,
        blocked_users: vec!["baduser".to_owned()],
        feed_urls: vec!["https://example.com/feed.xml".to_owned()],
        first_run_complete: true,
    };
    store.save(&settings).await.expect("save");
    assert_eq!(store.load().await.expect("load"), settings);
    assert!(store.save_password("alice", "secret"));
    assert_eq!(store.get_password("alice").as_deref(), Some("secret"));

    let unavailable = SettingsStore::new(db, Arc::new(MemoryPasswordStore::unavailable()));
    assert!(!unavailable.save_password("alice", "secret"));
    assert_eq!(unavailable.get_password("alice"), None);

    let mut bad = settings.clone();
    bad.username = String::new();
    assert!(matches!(
        store.save(&bad).await,
        Err(CoreError::InvalidInput(_))
    ));
    bad.username = "alice".to_owned();
    bad.upload_slots = 0;
    assert!(matches!(
        store.save(&bad).await,
        Err(CoreError::InvalidInput(_))
    ));
}

#[tokio::test]
async fn search_filters_cap_history_and_ten_thousand_results() {
    let db = Database::in_memory().await.expect("db");
    let mut manager = SearchManager::new(db.clone(), 5);
    let filters = SearchFilters {
        text: "flac".to_owned(),
        excluded_words: vec!["live".to_owned()],
        format: Some("flac".to_owned()),
        min_bitrate: Some(900),
        min_size: Some(10),
        max_size: Some(10_000),
        free_slot_only: true,
        min_score: None,
    };
    let tab = manager.start(filters.clone()).await.expect("start");
    assert!(tab.query.contains("-live"));
    manager.attach_token(tab.id, 11).await.expect("token");
    let files: Vec<SharedFile> = (0..10)
        .map(|index| SharedFile {
            path: format!("Album/track{index}.flac"),
            size: 1000 + index as u64,
            extension: String::new(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 1000,
            }],
        })
        .chain(std::iter::once(SharedFile {
            path: "Album/live track.flac".to_owned(),
            size: 1000,
            extension: String::new(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 1000,
            }],
        }))
        .chain(std::iter::once(SharedFile {
            path: "Album/track.mp3".to_owned(),
            size: 1000,
            extension: String::new(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 1000,
            }],
        }))
        .collect();
    let response = FileSearchResponse {
        username: "bob".to_owned(),
        token: 11,
        public_files: files,
        slot_available: true,
        upload_speed: 0,
        queued_uploads: 0,
        unknown: 0,
        private_files: Vec::new(),
    };
    let delta = manager
        .add_response(11, "bob", &response)
        .await
        .expect("add")
        .expect("delta");
    assert_eq!(delta.added.len(), 5);
    assert_eq!(delta.result_count, 5);
    assert!(delta.truncated);
    assert!(delta.added.iter().all(|item| item.path.ends_with(".flac")));
    assert!(delta.added.iter().all(|item| !item.path.contains("live")));
    assert_eq!(manager.tab(tab.id).unwrap().results.len(), 5);

    assert!(manager.stop(tab.id).await.expect("stop"));
    let stopped_delta = manager
        .add_response(11, "bob", &response)
        .await
        .expect("add");
    assert!(stopped_delta.is_none());

    let mut history = SearchManager::new(db.clone(), 5000);
    history.load_history().await.expect("history");
    assert_eq!(history.tabs().len(), 1);
    assert_eq!(history.tabs()[0].id, tab.id);
    assert!(history.tabs()[0].stopped);

    let big_tab = history
        .start(SearchFilters {
            text: "track".to_owned(),
            ..SearchFilters::default()
        })
        .await
        .expect("big start");
    history.attach_token(big_tab.id, 99).await.expect("token");
    let big_files: Vec<SharedFile> = (0..10_000)
        .map(|index| SharedFile {
            path: format!("Folder/track-{index}.mp3"),
            size: index as u64,
            extension: String::new(),
            attributes: Vec::new(),
        })
        .collect();
    let big = FileSearchResponse {
        username: "carol".to_owned(),
        token: 99,
        public_files: big_files,
        slot_available: true,
        upload_speed: 0,
        queued_uploads: 0,
        unknown: 0,
        private_files: Vec::new(),
    };
    let delta = history
        .add_response(99, "carol", &big)
        .await
        .expect("big add")
        .expect("big delta");
    assert_eq!(delta.result_count, 5000);
    assert!(delta.truncated);
    assert_eq!(history.tab(big_tab.id).unwrap().results.len(), 5000);
}

fn riff_chunk(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(tag);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn write_tagged_wav(path: &std::path::Path, samples: u32) {
    let data_len = samples * 2;
    let mut fmt = Vec::new();
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&1u16.to_le_bytes());
    fmt.extend_from_slice(&8000u32.to_le_bytes());
    fmt.extend_from_slice(&16000u32.to_le_bytes());
    fmt.extend_from_slice(&2u16.to_le_bytes());
    fmt.extend_from_slice(&16u16.to_le_bytes());
    let fmt_chunk = riff_chunk(b"fmt ", &fmt);
    let mut info = b"INFO".to_vec();
    info.extend(riff_chunk(b"INAM", b"Tone Title"));
    info.extend(riff_chunk(b"IART", b"Tone Artist"));
    info.extend(riff_chunk(b"IPRD", b"Tone Album"));
    let list_chunk = riff_chunk(b"LIST", &info);
    let data_chunk = riff_chunk(b"data", &vec![0u8; data_len as usize]);
    let mut file = std::fs::File::create(path).expect("wav");
    file.write_all(b"RIFF").unwrap();
    let size = 4 + fmt_chunk.len() + list_chunk.len() + data_chunk.len();
    file.write_all(&(size as u32).to_le_bytes()).unwrap();
    file.write_all(b"WAVE").unwrap();
    file.write_all(&fmt_chunk).unwrap();
    file.write_all(&list_chunk).unwrap();
    file.write_all(&data_chunk).unwrap();
}

#[tokio::test]
async fn scan_indexes_tags_duration_and_bitrate() {
    let db = Database::in_memory().await.expect("db");
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(root.join("Album")).unwrap();
    write_tagged_wav(&root.join("Album/tagged.wav"), 8000);

    let report = scan_shares(&db, std::slice::from_ref(&root))
        .await
        .expect("scan");
    assert_eq!(report.added, 1);
    let rows = db.list_shared_files().await.expect("rows");
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.path, "share\\Album\\tagged.wav");
    assert_eq!(row.format.as_deref(), Some("wav"));
    assert_eq!(row.duration, Some(1));
    assert!(row.bitrate.is_some_and(|bitrate| bitrate > 0));
    assert_eq!(row.title.as_deref(), Some("Tone Title"));
    assert_eq!(row.artist.as_deref(), Some("Tone Artist"));
    assert_eq!(row.album.as_deref(), Some("Tone Album"));
}
