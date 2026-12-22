use crateseek_core::{Database, Engine, MemoryPasswordStore, Settings};
use crateseek_mockslsk::{MockPeer, MockPeerConfig, MockServer, MockServerConfig};
use crateseek_protocol::{PeerMessage, ServerResponse};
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

#[tokio::test]
async fn background_scan_runs_initially_and_periodically_incrementally() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(&root).expect("share");
    std::fs::write(root.join("one.txt"), b"first").expect("file");
    let db = Database::in_memory().await.expect("db");
    let mut engine = Engine::new(db.clone(), Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    let mut settings = base_settings("alice", &temp.path().join("downloads"));
    settings.share_folders = vec![root.clone()];
    engine
        .update_settings(settings, None)
        .await
        .expect("settings");
    engine.set_share_scan_interval(Duration::from_millis(80));
    assert!(engine.list_shared_files().await.expect("rows").is_empty());

    let _ = engine
        .next_event(Duration::from_millis(5))
        .await
        .expect("initial poll");
    let rows = engine.list_shared_files().await.expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path, "share\\one.txt");

    let mut sentinel = rows.clone();
    sentinel[0].title = Some("sentinel".to_owned());
    sentinel[0].duration = Some(4242);
    db.upsert_shared_files(&sentinel).await.expect("sentinel");
    std::fs::write(root.join("two.txt"), b"second").expect("second file");

    let rows = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let _ = engine
                .next_event(Duration::from_millis(20))
                .await
                .expect("poll");
            let rows = engine.list_shared_files().await.expect("rows");
            if rows.len() == 2 {
                break rows;
            }
        }
    })
    .await
    .expect("periodic scan timed out");
    let one = rows
        .iter()
        .find(|row| row.path == "share\\one.txt")
        .expect("one row");
    assert_eq!(one.title.as_deref(), Some("sentinel"));
    assert_eq!(one.duration, Some(4242));
    assert!(rows.iter().any(|row| row.path == "share\\two.txt"));
}

#[tokio::test]
async fn background_scan_updates_session_share_index() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(&root).expect("share");
    std::fs::write(root.join("tone.bin"), b"tone").expect("file");
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let peer = MockPeer::start(MockPeerConfig::new("bob"))
        .await
        .expect("peer");
    server.register_peer(&peer);
    let mut engine = new_engine().await;
    let mut settings = base_settings("alice", &temp.path().join("downloads"));
    settings.share_folders = vec![root];
    engine
        .update_settings(settings, Some("secret".to_owned()))
        .await
        .expect("settings");
    engine.connect_to(server.addr()).await.expect("connect");
    let _ = engine
        .next_event(Duration::from_millis(5))
        .await
        .expect("initial poll");
    server
        .push_to_client(
            "alice",
            ServerResponse::SearchRequest {
                username: "bob".to_owned(),
                token: 77,
                query: "tone".to_owned(),
            },
        )
        .await
        .expect("push search");
    let response = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let _ = engine
                .next_event(Duration::from_millis(300))
                .await
                .expect("poll");
            let found = peer.received_messages().into_iter().find_map(|message| {
                if let PeerMessage::FileSearchResponse(response) = message
                    && response.token == 77
                {
                    Some(response)
                } else {
                    None
                }
            });
            if let Some(response) = found {
                return response;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("search response timed out");
    assert_eq!(response.username, "alice");
    assert!(
        response
            .public_files
            .iter()
            .any(|file| file.path == "share\\tone.bin")
    );
}

#[tokio::test]
async fn background_scan_skips_without_share_folders() {
    let mut engine = new_engine().await;
    let _ = engine
        .next_event(Duration::from_millis(5))
        .await
        .expect("poll");
    assert!(engine.list_shared_files().await.expect("rows").is_empty());
}
