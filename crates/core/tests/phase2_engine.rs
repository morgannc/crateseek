use crateseek_core::{
    Database, Engine, EngineEvent, MemoryPasswordStore, Settings, TransferDirection, TransferState,
    partial_path,
};
use crateseek_mockslsk::{MockPeer, MockPeerConfig, MockServer, MockServerConfig};
use crateseek_protocol::{FileAttribute, ShareFolder, SharedFile};
use std::sync::Arc;
use std::time::Duration;

fn base_settings(username: &str, download_dir: &std::path::Path) -> Settings {
    Settings {
        username: username.to_owned(),
        listen_port: 0,
        download_dir: download_dir.to_path_buf(),
        upload_slots: 2,
        first_run_complete: true,
        ..Settings::default()
    }
}

async fn new_engine() -> Engine {
    let db = Database::in_memory().await.expect("db");
    Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine")
}

async fn wait_event(engine: &mut Engine, predicate: impl Fn(&EngineEvent) -> bool) -> EngineEvent {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let event = engine
                .next_event(Duration::from_millis(50))
                .await
                .expect("next event");
            if let Some(event) = event
                && predicate(&event)
            {
                return event;
            }
        }
    })
    .await
    .expect("engine event timed out")
}

#[tokio::test]
async fn browse_user_shares_and_folder_contents_via_engine() {
    let temp = tempfile::tempdir().expect("temp");
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let peer = MockPeer::start(MockPeerConfig::new("bob").with_shares(vec![ShareFolder {
        path: "Music".to_owned(),
        files: vec![SharedFile {
            path: "track.mp3".to_owned(),
            size: 1234,
            extension: "mp3".to_owned(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 320,
            }],
        }],
    }]))
    .await
    .expect("peer");
    server.register_peer(&peer);
    let mut engine = new_engine().await;
    engine
        .update_settings(
            base_settings("alice", &temp.path().join("downloads")),
            Some("secret".to_owned()),
        )
        .await
        .expect("settings");
    engine.connect_to(server.addr()).await.expect("connect");

    engine.browse_user("bob").await.expect("browse");
    let event = wait_event(&mut engine, |event| {
        matches!(event, EngineEvent::BrowseShares { .. })
    })
    .await;
    match event {
        EngineEvent::BrowseShares { username, folders } => {
            assert_eq!(username, "bob");
            assert_eq!(folders.len(), 1);
            assert_eq!(folders[0].path, "Music");
            assert_eq!(folders[0].files.len(), 1);
            assert_eq!(folders[0].files[0].path, "Music\\track.mp3");
            assert_eq!(folders[0].files[0].size, 1234);
        }
        other => panic!("unexpected event {other:?}"),
    }

    let token = engine.browse_folder("bob", "Music").await.expect("folder");
    assert!(token > 0);
    let event = wait_event(&mut engine, |event| {
        matches!(event, EngineEvent::FolderContents { .. })
    })
    .await;
    match event {
        EngineEvent::FolderContents {
            username,
            folder,
            folders,
        } => {
            assert_eq!(username, "bob");
            assert_eq!(folder, "Music");
            assert_eq!(folders.len(), 1);
            assert_eq!(folders[0].path, "Music");
            assert_eq!(folders[0].files[0].path, "Music\\track.mp3");
        }
        other => panic!("unexpected event {other:?}"),
    }
}

#[tokio::test]
async fn download_folder_queues_all_files() {
    let temp = tempfile::tempdir().expect("temp");
    let download_dir = temp.path().join("downloads");
    let mut engine = new_engine().await;
    engine
        .update_settings(base_settings("alice", &download_dir), None)
        .await
        .expect("settings");
    let files = vec![
        SharedFile {
            path: "Music\\Album\\one.mp3".to_owned(),
            size: 11,
            extension: "mp3".to_owned(),
            attributes: Vec::new(),
        },
        SharedFile {
            path: "Music\\Album\\two.flac".to_owned(),
            size: 22,
            extension: "flac".to_owned(),
            attributes: Vec::new(),
        },
    ];
    let records = engine
        .download_folder("bob", &files)
        .await
        .expect("download folder");
    assert_eq!(records.len(), 2);
    assert_eq!(engine.list_transfers().await.expect("list").len(), 2);
    for (record, expected) in records.iter().zip(["one.mp3", "two.flac"]) {
        assert_eq!(record.direction, TransferDirection::Download);
        assert_eq!(record.state, TransferState::Queued);
        assert_eq!(record.username, "bob");
        assert_eq!(
            std::path::Path::new(&record.local_path)
                .file_name()
                .and_then(|name| name.to_str()),
            Some(expected)
        );
        assert!(
            std::path::Path::new(&record.local_path)
                .parent()
                .is_some_and(|parent| parent == download_dir)
        );
    }
}

#[tokio::test]
async fn pause_keeps_row_and_partial_and_cancel_removes_both() {
    let temp = tempfile::tempdir().expect("temp");
    let download_dir = temp.path().join("downloads");
    let engine = new_engine().await;
    let mut engine = engine;
    engine
        .update_settings(base_settings("alice", &download_dir), None)
        .await
        .expect("settings");
    let record = engine
        .transfers()
        .enqueue_download("bob", "Music\\track.bin", 1000, &download_dir)
        .await
        .expect("enqueue");
    let partial = partial_path(&record.local_path);
    if let Some(parent) = partial.parent() {
        std::fs::create_dir_all(parent).expect("download dir");
    }
    std::fs::write(&partial, b"partial data").expect("partial");
    engine
        .transfers()
        .update_state(record.id, &TransferState::Transferring, Some(12), None)
        .await
        .expect("state");

    let paused = engine
        .pause_transfer(record.id)
        .await
        .expect("pause")
        .expect("paused row");
    assert_eq!(paused.state, TransferState::Paused);
    assert_eq!(paused.offset, 12);
    assert!(
        engine
            .transfers()
            .get(record.id)
            .await
            .expect("get")
            .is_some()
    );
    assert_eq!(
        std::fs::read(&partial).expect("partial data"),
        b"partial data"
    );

    let cancelled = engine
        .cancel_transfer(record.id)
        .await
        .expect("cancel")
        .expect("cancelled row");
    assert_eq!(cancelled.id, record.id);
    assert!(
        engine
            .transfers()
            .get(record.id)
            .await
            .expect("get")
            .is_none()
    );
    assert!(engine.list_transfers().await.expect("list").is_empty());
    assert!(!partial.exists());
}

#[tokio::test]
async fn restart_recovery_preserves_saved_and_pauses_interrupted_states() {
    let temp = tempfile::tempdir().expect("temp");
    let db = Database::in_memory().await.expect("db");
    let engine = Engine::new(db.clone(), Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    let names = [
        "queued",
        "paused",
        "completed",
        "connecting",
        "transferring",
        "failed",
    ];
    let mut ids = Vec::new();
    for name in names {
        let record = engine
            .transfers()
            .enqueue_download("bob", &format!("Music\\{name}.bin"), 100, temp.path())
            .await
            .expect("enqueue");
        ids.push((name, record.id));
    }
    let id_for = |name: &str| {
        ids.iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, id)| *id)
            .expect("id")
    };
    engine
        .transfers()
        .update_state(id_for("paused"), &TransferState::Paused, Some(10), None)
        .await
        .expect("paused");
    engine
        .transfers()
        .update_state(
            id_for("completed"),
            &TransferState::Completed,
            Some(100),
            None,
        )
        .await
        .expect("completed");
    engine
        .transfers()
        .update_state(
            id_for("connecting"),
            &TransferState::Connecting,
            Some(20),
            Some(7),
        )
        .await
        .expect("connecting");
    engine
        .transfers()
        .update_state(
            id_for("transferring"),
            &TransferState::Transferring,
            Some(40),
            None,
        )
        .await
        .expect("transferring");
    engine
        .transfers()
        .update_state(
            id_for("failed"),
            &TransferState::Failed {
                reason: "boom".to_owned(),
            },
            Some(5),
            None,
        )
        .await
        .expect("failed");
    drop(engine);

    let recovered = Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("recover");
    let mut recovered_rows = Vec::new();
    for (name, id) in &ids {
        let row = recovered
            .transfers()
            .get(*id)
            .await
            .expect("get")
            .expect("row");
        recovered_rows.push((*name, row));
    }
    let row_for = |name: &str| {
        recovered_rows
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, row)| row)
            .expect("row")
    };
    assert_eq!(row_for("queued").state, TransferState::Queued);
    assert_eq!(row_for("paused").state, TransferState::Paused);
    assert_eq!(row_for("paused").offset, 10);
    assert_eq!(row_for("completed").state, TransferState::Completed);
    assert_eq!(row_for("completed").offset, 100);
    assert_eq!(row_for("connecting").state, TransferState::Paused);
    assert_eq!(row_for("connecting").offset, 20);
    assert_eq!(row_for("transferring").state, TransferState::Paused);
    assert_eq!(row_for("transferring").offset, 40);
    assert_eq!(
        row_for("failed").state,
        TransferState::Failed {
            reason: "boom".to_owned()
        }
    );
    assert_eq!(row_for("failed").offset, 5);
}
