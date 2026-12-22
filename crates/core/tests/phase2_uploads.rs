use crateseek_core::{
    Database, Engine, MemoryPasswordStore, Settings, TransferDirection, TransferRecord,
    TransferState,
};
use crateseek_mockslsk::{MockServer, MockServerConfig};
use crateseek_protocol::{
    ConnectionType, PeerInitMessage, PeerMessage, TransferDirection as PeerDirection,
    read_peer_message, write_peer_init, write_peer_message,
};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::mpsc;

struct RawPeer {
    send: OwnedWriteHalf,
    incoming: mpsc::UnboundedReceiver<PeerMessage>,
}

impl RawPeer {
    async fn connect(port: u16, username: &str) -> Self {
        let stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("raw peer connect");
        let (read_half, mut write_half) = stream.into_split();
        let init = PeerInitMessage::PeerInit {
            username: username.to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        };
        write_peer_init(&mut write_half, &init)
            .await
            .expect("peer init");
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            read_loop(read_half, tx).await;
        });
        Self {
            send: write_half,
            incoming: rx,
        }
    }

    async fn send(&mut self, message: &PeerMessage) {
        write_peer_message(&mut self.send, message)
            .await
            .expect("send peer message");
    }

    fn try_recv(&mut self) -> Option<PeerMessage> {
        self.incoming.try_recv().ok()
    }
}

async fn read_loop(mut read_half: OwnedReadHalf, tx: mpsc::UnboundedSender<PeerMessage>) {
    while let Ok(Some(message)) = read_peer_message(&mut read_half).await {
        if tx.send(message).is_err() {
            break;
        }
    }
}

fn base_settings(username: &str, download_dir: &std::path::Path) -> Settings {
    Settings {
        username: username.to_owned(),
        listen_port: 0,
        download_dir: download_dir.to_path_buf(),
        upload_slots: 1,
        first_run_complete: true,
        ..Settings::default()
    }
}

async fn connected_engine(settings: Settings, server: &MockServer) -> Engine {
    let db = Database::in_memory().await.expect("db");
    let mut engine = Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    engine
        .update_settings(settings, Some("secret".to_owned()))
        .await
        .expect("settings");
    engine.connect_to(server.addr()).await.expect("connect");
    engine
}

async fn wait_transfers(
    engine: &mut Engine,
    predicate: impl Fn(&[TransferRecord]) -> bool,
) -> Vec<TransferRecord> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let _ = engine.next_event(Duration::from_millis(20)).await;
            let records = engine.list_transfers().await.expect("list transfers");
            if predicate(&records) {
                return records;
            }
        }
    })
    .await
    .expect("transfers timed out")
}

async fn wait_peer_message(
    engine: &mut Engine,
    peer: &mut RawPeer,
    predicate: impl Fn(&PeerMessage) -> bool,
) -> PeerMessage {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let _ = engine.next_event(Duration::from_millis(20)).await;
            while let Some(message) = peer.try_recv() {
                if predicate(&message) {
                    return message;
                }
            }
        }
    })
    .await
    .expect("peer message timed out")
}

#[tokio::test]
async fn upload_slots_queue_excess_and_start_when_slot_frees() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(&root).expect("share");
    std::fs::write(root.join("a.bin"), b"first").expect("first");
    std::fs::write(root.join("b.bin"), b"second").expect("second");
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let mut settings = base_settings("alice", &temp.path().join("downloads"));
    settings.share_folders = vec![root];
    settings.upload_slots = 1;
    let mut engine = connected_engine(settings, &server).await;
    engine.scan_shares().await.expect("scan");
    let port = engine.listen_port().expect("port");
    let mut peer = RawPeer::connect(port, "bob").await;
    peer.send(&PeerMessage::QueueUpload {
        path: "share\\a.bin".to_owned(),
    })
    .await;
    peer.send(&PeerMessage::QueueUpload {
        path: "share\\b.bin".to_owned(),
    })
    .await;

    let records = wait_transfers(&mut engine, |records| {
        records.len() == 2
            && records.iter().any(|record| {
                record.remote_path == "share\\a.bin" && record.state == TransferState::Connecting
            })
            && records.iter().any(|record| {
                record.remote_path == "share\\b.bin" && record.state == TransferState::Queued
            })
    })
    .await;
    assert!(
        records
            .iter()
            .all(|record| record.direction == TransferDirection::Upload)
    );
    let queued = wait_peer_message(&mut engine, &mut peer, |message| {
        matches!(message, PeerMessage::PlaceInQueueResponse { .. })
    })
    .await;
    match queued {
        PeerMessage::PlaceInQueueResponse { path, place } => {
            assert_eq!(path, "share\\b.bin");
            assert_eq!(place, 1);
        }
        other => panic!("unexpected message {other:?}"),
    }

    let first = records
        .iter()
        .find(|record| record.remote_path == "share\\a.bin")
        .expect("first upload");
    let token = first.token.expect("upload token");
    peer.send(&PeerMessage::TransferResponse {
        token,
        allowed: false,
        reason: Some("denied".to_owned()),
        file_size: None,
    })
    .await;
    let records = wait_transfers(&mut engine, |records| {
        records.iter().any(|record| {
            record.remote_path == "share\\a.bin"
                && matches!(&record.state, TransferState::Failed { reason } if reason == "denied")
        }) && records.iter().any(|record| {
            record.remote_path == "share\\b.bin"
                && record.state == TransferState::Connecting
                && record.token.is_some()
        })
    })
    .await;
    assert_eq!(records.len(), 2);
}

#[tokio::test]
async fn accepted_download_response_omits_file_size() {
    let temp = tempfile::tempdir().expect("temp");
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let settings = base_settings("alice", &temp.path().join("downloads"));
    let mut engine = connected_engine(settings, &server).await;
    let port = engine.listen_port().expect("port");
    let mut peer = RawPeer::connect(port, "bob").await;
    peer.send(&PeerMessage::QueueUpload {
        path: "probe\\missing.bin".to_owned(),
    })
    .await;
    let denied = wait_peer_message(&mut engine, &mut peer, |message| {
        matches!(message, PeerMessage::UploadDenied { .. })
    })
    .await;
    assert!(matches!(denied, PeerMessage::UploadDenied { .. }));

    let path = "Music\\track.mp3";
    let record = engine
        .enqueue_download("bob", path, 1234)
        .await
        .expect("enqueue");
    let queued = wait_peer_message(
        &mut engine,
        &mut peer,
        |message| matches!(message, PeerMessage::QueueUpload { path: queued } if queued == path),
    )
    .await;
    assert!(matches!(queued, PeerMessage::QueueUpload { .. }));

    peer.send(&PeerMessage::TransferRequest {
        direction: PeerDirection::Upload,
        token: 42,
        path: path.to_owned(),
        file_size: Some(1234),
    })
    .await;
    let reply = wait_peer_message(&mut engine, &mut peer, |message| {
        matches!(message, PeerMessage::TransferResponse { token: 42, .. })
    })
    .await;
    match reply {
        PeerMessage::TransferResponse {
            token,
            allowed,
            reason,
            file_size,
        } => {
            assert_eq!(token, 42);
            assert!(allowed);
            assert_eq!(reason, None);
            assert_eq!(file_size, None);
        }
        other => panic!("unexpected reply {other:?}"),
    }
    let records = wait_transfers(&mut engine, |records| {
        records.iter().any(|item| {
            item.id == record.id
                && item.state == TransferState::Connecting
                && item.token == Some(42)
        })
    })
    .await;
    assert_eq!(records.len(), 1);
}

#[tokio::test]
async fn blocked_user_upload_request_is_denied() {
    let temp = tempfile::tempdir().expect("temp");
    let root = temp.path().join("share");
    std::fs::create_dir_all(&root).expect("share");
    std::fs::write(root.join("blocked.bin"), b"content").expect("file");
    let server = MockServer::start(MockServerConfig::new().with_user("alice", "secret"))
        .await
        .expect("server");
    let mut settings = base_settings("alice", &temp.path().join("downloads"));
    settings.share_folders = vec![root];
    settings.blocked_users = vec!["bob".to_owned()];
    let mut engine = connected_engine(settings, &server).await;
    engine.scan_shares().await.expect("scan");
    let port = engine.listen_port().expect("port");
    let mut peer = RawPeer::connect(port, "bob").await;
    peer.send(&PeerMessage::QueueUpload {
        path: "share\\blocked.bin".to_owned(),
    })
    .await;
    let reply = wait_peer_message(&mut engine, &mut peer, |message| {
        matches!(message, PeerMessage::UploadDenied { .. })
    })
    .await;
    match reply {
        PeerMessage::UploadDenied { path, reason } => {
            assert_eq!(path, "share\\blocked.bin");
            assert_eq!(reason, "User is banned.");
        }
        other => panic!("unexpected message {other:?}"),
    }
    assert!(engine.list_transfers().await.expect("transfers").is_empty());
}
