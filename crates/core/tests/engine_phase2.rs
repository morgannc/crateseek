use crateseek_core::{
    Database, Engine, EngineEvent, MemoryPasswordStore, SearchFilters, Settings, TransferRecord,
    TransferState, partial_path,
};
use crateseek_mockslsk::{MockPeer, MockPeerConfig, MockServer, MockServerConfig, PeerMode};
use crateseek_protocol::{
    ConnectionType, FileAttribute, FileOffset, PeerInitMessage, PeerMessage, ServerResponse,
    ShareFolder, SharedFile, TransferDirection, read_peer_init, read_peer_message,
    write_peer_message,
};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

fn pattern_bytes(len: usize) -> Vec<u8> {
    (0..len)
        .map(|index| ((index * 31 + 7) % 251) as u8)
        .collect()
}

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

fn base_settings(username: &str, download_dir: &std::path::Path) -> Settings {
    Settings {
        username: username.to_owned(),
        listen_port: 0,
        download_dir: download_dir.to_path_buf(),
        max_search_results: 5000,
        upload_slots: 2,
        first_run_complete: true,
        ..Settings::default()
    }
}

async fn wait_for_search_delta(engine: &mut Engine, search_id: i64) -> crateseek_core::SearchDelta {
    let result = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(EngineEvent::SearchDelta(delta)) = engine
                .next_event(Duration::from_millis(100))
                .await
                .expect("next event")
                && delta.search_id == search_id
            {
                return delta;
            }
        }
    })
    .await;
    result.expect("search delta timed out")
}

async fn wait_for_transfer(
    engine: &mut Engine,
    id: i64,
    predicate: impl Fn(&TransferRecord) -> bool,
) -> TransferRecord {
    let result = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let _ = engine.next_event(Duration::from_millis(100)).await;
            if let Ok(Some(record)) = engine.transfers().get(id).await
                && predicate(&record)
            {
                return record;
            }
        }
    })
    .await;
    result.expect("transfer condition timed out")
}

#[tokio::test]
async fn search_download_interrupt_resume_checksum() {
    let temp = tempfile::tempdir().expect("temp");
    let source_path = temp.path().join("source.bin");
    let source = pattern_bytes(1_048_576);
    std::fs::write(&source_path, &source).expect("source");
    let download_dir = temp.path().join("downloads");

    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let peer = MockPeer::start(
        MockPeerConfig::new("bob")
            .with_mode(PeerMode::Direct)
            .with_shares(vec![ShareFolder {
                path: "Music".to_owned(),
                files: vec![SharedFile {
                    path: "track.mp3".to_owned(),
                    size: source.len() as u64,
                    extension: String::new(),
                    attributes: vec![FileAttribute {
                        code: 0,
                        value: 320,
                    }],
                }],
            }])
            .with_auto_transfer()
            .with_file_source("Music\\track.mp3", &source_path)
            .with_interrupt_after(200_000),
    )
    .await
    .expect("peer");
    server.register_peer(&peer);

    let db = Database::in_memory().await.expect("db");
    let mut engine = Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    engine
        .update_settings(
            base_settings("alice", &download_dir),
            Some("secret".to_owned()),
        )
        .await
        .expect("settings");
    engine.connect_to(server.addr()).await.expect("connect");

    let tab = engine
        .search_start(SearchFilters {
            text: "track".to_owned(),
            ..SearchFilters::default()
        })
        .await
        .expect("search");
    let delta = wait_for_search_delta(&mut engine, tab.id).await;
    assert_eq!(delta.added.len(), 1);
    let result = &delta.added[0];
    assert_eq!(result.username, "bob");
    assert_eq!(result.path, "Music\\track.mp3");

    let queued = engine
        .enqueue_download(&result.username, &result.path, result.size)
        .await
        .expect("enqueue");
    let interrupted = wait_for_transfer(&mut engine, queued.id, |record| {
        matches!(record.state, TransferState::Failed { .. })
    })
    .await;
    match &interrupted.state {
        TransferState::Failed { reason } => assert_eq!(reason, "connection interrupted"),
        other => panic!("unexpected state {other:?}"),
    }
    assert_eq!(interrupted.offset, 200_000);
    let partial = partial_path(&interrupted.local_path);
    assert_eq!(std::fs::metadata(&partial).expect("partial").len(), 200_000);

    engine
        .retry_transfer(queued.id)
        .await
        .expect("retry")
        .expect("retried");
    let completed = wait_for_transfer(&mut engine, queued.id, |record| {
        matches!(record.state, TransferState::Completed)
    })
    .await;
    assert_eq!(completed.offset, source.len() as u64);
    assert!(!partial.exists());
    let downloaded = std::fs::read(&completed.local_path).expect("downloaded");
    assert_eq!(sha256(&downloaded), sha256(&source));
}

#[tokio::test]
async fn remote_peer_search_and_download_from_our_shares_blocking_traversal() {
    let temp = tempfile::tempdir().expect("temp");
    let share_root = temp.path().join("share");
    std::fs::create_dir_all(share_root.join("Music")).expect("share dir");
    let source_path = share_root.join("Music/song.mp3");
    let source = pattern_bytes(300_000);
    std::fs::write(&source_path, &source).expect("source");
    let download_dir = temp.path().join("downloads");

    let db = Database::in_memory().await.expect("db");
    let mut engine = Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    let mut settings = base_settings("alice", &download_dir);
    settings.share_folders = vec![share_root.clone()];
    engine
        .update_settings(settings, Some("secret".to_owned()))
        .await
        .expect("settings");
    let report = engine.scan_shares().await.expect("scan");
    assert_eq!(report.added, 1);

    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let remote_listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
    let remote_addr = remote_listener.local_addr().expect("addr");
    server.register_peer_address("remote", remote_addr);
    engine.connect_to(server.addr()).await.expect("connect");

    let (done_tx, mut done_rx) = oneshot::channel::<Result<Vec<u8>, String>>();
    let source_for_task = source.clone();
    let remote_task = tokio::spawn(async move {
        let result = async {
            let (mut stream, _) = TcpListener::accept(&remote_listener)
                .await
                .map_err(|err| err.to_string())?;
            let init = read_peer_init(&mut stream)
                .await
                .map_err(|err| err.to_string())?
                .ok_or_else(|| "missing peer init".to_owned())?;
            match init {
                PeerInitMessage::PeerInit {
                    username,
                    connection_type,
                    ..
                } => {
                    if username != "alice" || connection_type != ConnectionType::Peer {
                        return Err(format!("unexpected init {username} {connection_type:?}"));
                    }
                }
                other => return Err(format!("unexpected init {other:?}")),
            }
            let response = read_peer_message(&mut stream)
                .await
                .map_err(|err| err.to_string())?
                .ok_or_else(|| "missing search response".to_owned())?;
            let PeerMessage::FileSearchResponse(response) = response else {
                return Err(format!("unexpected peer message {response:?}"));
            };
            if response.token != 55 {
                return Err("unexpected token".to_owned());
            }
            let file = response
                .public_files
                .first()
                .cloned()
                .ok_or_else(|| "no search results".to_owned())?;
            for bad in ["../../etc/passwd", "/etc/passwd", "share\\..\\secret.txt"] {
                write_peer_message(
                    &mut stream,
                    &PeerMessage::QueueUpload {
                        path: bad.to_owned(),
                    },
                )
                .await
                .map_err(|err| err.to_string())?;
                let reply = read_peer_message(&mut stream)
                    .await
                    .map_err(|err| err.to_string())?
                    .ok_or_else(|| "missing denial".to_owned())?;
                match reply {
                    PeerMessage::UploadDenied { path, .. } if path == bad => {}
                    other => return Err(format!("expected UploadDenied for {bad}, got {other:?}")),
                }
            }
            write_peer_message(
                &mut stream,
                &PeerMessage::QueueUpload {
                    path: file.path.clone(),
                },
            )
            .await
            .map_err(|err| err.to_string())?;
            let request = loop {
                let message = read_peer_message(&mut stream)
                    .await
                    .map_err(|err| err.to_string())?
                    .ok_or_else(|| "missing transfer request".to_owned())?;
                match message {
                    PeerMessage::TransferRequest {
                        direction: TransferDirection::Upload,
                        token,
                        path,
                        file_size,
                    } => break (token, path, file_size),
                    PeerMessage::PlaceInQueueResponse { .. } => continue,
                    other => return Err(format!("unexpected upload reply {other:?}")),
                }
            };
            let (token, _path, file_size) = request;
            write_peer_message(
                &mut stream,
                &PeerMessage::TransferResponse {
                    token,
                    allowed: true,
                    reason: None,
                    file_size,
                },
            )
            .await
            .map_err(|err| err.to_string())?;

            let (mut file_stream, _) = TcpListener::accept(&remote_listener)
                .await
                .map_err(|err| err.to_string())?;
            let init = read_peer_init(&mut file_stream)
                .await
                .map_err(|err| err.to_string())?
                .ok_or_else(|| "missing file init".to_owned())?;
            match init {
                PeerInitMessage::PeerInit {
                    connection_type: ConnectionType::File,
                    ..
                } => {}
                other => return Err(format!("unexpected file init {other:?}")),
            }
            let mut token_bytes = [0u8; 4];
            file_stream
                .read_exact(&mut token_bytes)
                .await
                .map_err(|err| err.to_string())?;
            if u32::from_le_bytes(token_bytes) != token {
                return Err("file token mismatch".to_owned());
            }
            file_stream
                .write_all(&FileOffset { offset: 0 }.encode())
                .await
                .map_err(|err| err.to_string())?;
            let mut received = Vec::new();
            file_stream
                .read_to_end(&mut received)
                .await
                .map_err(|err| err.to_string())?;
            if received != source_for_task {
                return Err(format!(
                    "downloaded bytes differ: got {} expected {}",
                    received.len(),
                    source_for_task.len()
                ));
            }
            Ok(received)
        }
        .await;
        let _ = done_tx.send(result);
    });

    server
        .push_to_client(
            "alice",
            ServerResponse::SearchRequest {
                username: "remote".to_owned(),
                token: 55,
                query: "song".to_owned(),
            },
        )
        .await
        .expect("push search");

    let outcome = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let _ = engine.next_event(Duration::from_millis(100)).await;
            if let Ok(result) = done_rx.try_recv() {
                return result;
            }
        }
    })
    .await
    .expect("remote download timed out");
    let received = outcome.expect("remote download failed");
    assert_eq!(received, source);
    remote_task.await.expect("remote task");
    let transfers = engine.list_transfers().await.expect("transfers");
    assert!(transfers.iter().any(|record| {
        record.direction == crateseek_core::TransferDirection::Upload
            && matches!(record.state, TransferState::Completed)
    }));
}
