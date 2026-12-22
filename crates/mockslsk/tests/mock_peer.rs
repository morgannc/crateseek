use crateseek_mockslsk::{MockPeer, MockPeerConfig, PeerMode};
use crateseek_protocol::{
    ConnectionType, FileAttribute, PeerInitMessage, PeerMessage, ShareFolder, SharedFile,
    TransferDirection, read_peer_message, write_peer_init, write_peer_message,
};
use std::time::{Duration, Instant};
use tokio::net::TcpStream;

fn shares() -> Vec<ShareFolder> {
    vec![ShareFolder {
        path: "Music\\Album".to_owned(),
        files: vec![SharedFile {
            path: "track.mp3".to_owned(),
            size: 4242,
            extension: String::new(),
            attributes: vec![FileAttribute {
                code: 0,
                value: 320,
            }],
        }],
    }]
}

#[tokio::test]
async fn serves_shares_queue_and_transfer_messages() {
    let peer = MockPeer::start(
        MockPeerConfig::new("bob")
            .with_mode(PeerMode::Direct)
            .with_shares(shares())
            .with_queue_place(5)
            .with_auto_transfer(),
    )
    .await
    .expect("peer");

    let mut stream = TcpStream::connect(peer.addr()).await.expect("connect");
    write_peer_init(
        &mut stream,
        &PeerInitMessage::PeerInit {
            username: "client".to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        },
    )
    .await
    .expect("init");

    write_peer_message(&mut stream, &PeerMessage::GetShareFileList)
        .await
        .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    match reply {
        PeerMessage::SharedFileListResponse(response) => {
            assert_eq!(response.public_folders.len(), 1);
            assert_eq!(
                response.public_folders[0].files[0].path,
                "Music\\Album\\track.mp3"
            );
        }
        other => panic!("unexpected reply: {other:?}"),
    }

    write_peer_message(
        &mut stream,
        &PeerMessage::QueueUpload {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
    )
    .await
    .expect("send");
    let first = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(
        first,
        PeerMessage::PlaceInQueueResponse { place: 5, .. }
    ));
    let second = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(
        second,
        PeerMessage::TransferRequest {
            direction: TransferDirection::Upload,
            file_size: Some(4242),
            ..
        }
    ));

    write_peer_message(
        &mut stream,
        &PeerMessage::TransferRequest {
            direction: TransferDirection::Download,
            token: 12,
            path: "Music\\Album\\track.mp3".to_owned(),
            file_size: None,
        },
    )
    .await
    .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(
        reply,
        PeerMessage::TransferResponse {
            allowed: false,
            reason: Some(ref reason),
            ..
        } if reason == "Queued"
    ));

    write_peer_message(
        &mut stream,
        &PeerMessage::PlaceInQueueRequest {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
    )
    .await
    .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(
        reply,
        PeerMessage::PlaceInQueueResponse { place: 5, .. }
    ));

    write_peer_message(&mut stream, &PeerMessage::UserInfoRequest)
        .await
        .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(reply, PeerMessage::UserInfoResponse(_)));
}

#[tokio::test]
async fn reports_denied_and_failed_uploads() {
    let denied = MockPeer::start(
        MockPeerConfig::new("denied")
            .with_shares(shares())
            .with_upload_denied("File not shared."),
    )
    .await
    .expect("peer");
    let mut stream = TcpStream::connect(denied.addr()).await.expect("connect");
    write_peer_init(
        &mut stream,
        &PeerInitMessage::PeerInit {
            username: "client".to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        },
    )
    .await
    .expect("init");
    write_peer_message(
        &mut stream,
        &PeerMessage::QueueUpload {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
    )
    .await
    .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(
        reply,
        PeerMessage::UploadDenied { ref reason, .. } if reason == "File not shared."
    ));

    let failed = MockPeer::start(
        MockPeerConfig::new("failed")
            .with_shares(shares())
            .with_upload_failure(),
    )
    .await
    .expect("peer");
    let mut stream = TcpStream::connect(failed.addr()).await.expect("connect");
    write_peer_init(
        &mut stream,
        &PeerInitMessage::PeerInit {
            username: "client".to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        },
    )
    .await
    .expect("init");
    write_peer_message(
        &mut stream,
        &PeerMessage::QueueUpload {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
    )
    .await
    .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(reply, PeerMessage::UploadFailed { .. }));
}

#[tokio::test]
async fn peer_delay_and_received_capture() {
    let peer = MockPeer::start(
        MockPeerConfig::new("slow")
            .with_shares(shares())
            .with_delay(Duration::from_millis(80)),
    )
    .await
    .expect("peer");
    let mut stream = TcpStream::connect(peer.addr()).await.expect("connect");
    write_peer_init(
        &mut stream,
        &PeerInitMessage::PeerInit {
            username: "client".to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        },
    )
    .await
    .expect("init");
    let started = Instant::now();
    write_peer_message(&mut stream, &PeerMessage::GetShareFileList)
        .await
        .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(reply, PeerMessage::SharedFileListResponse(_)));
    assert!(started.elapsed() >= Duration::from_millis(60));

    write_peer_message(
        &mut stream,
        &PeerMessage::FolderContentsRequest {
            token: 3,
            folder: "Music\\Album".to_owned(),
        },
    )
    .await
    .expect("send");
    let reply = read_peer_message(&mut stream)
        .await
        .expect("read")
        .expect("message");
    assert!(matches!(
        reply,
        PeerMessage::FolderContentsResponse(ref response)
            if response.folders.len() == 1 && response.token == 3
    ));
    assert!(
        peer.received_messages()
            .iter()
            .any(|message| matches!(message, PeerMessage::FolderContentsRequest { .. }))
    );
}

#[tokio::test]
async fn file_requests_resolve_full_virtual_path() {
    let peer = MockPeer::start(MockPeerConfig::new("bob").with_shares(shares()))
        .await
        .expect("peer");
    let mut stream = TcpStream::connect(peer.addr()).await.expect("connect");
    write_peer_init(
        &mut stream,
        &PeerInitMessage::PeerInit {
            username: "client".to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        },
    )
    .await
    .expect("init");

    for (path, expected) in [
        ("Music\\Album\\track.mp3", true),
        ("Music/Album/track.mp3", true),
        ("track.mp3", false),
        ("../Music/Album/track.mp3", false),
    ] {
        write_peer_message(
            &mut stream,
            &PeerMessage::TransferRequest {
                direction: TransferDirection::Upload,
                token: 7,
                path: path.to_owned(),
                file_size: Some(0),
            },
        )
        .await
        .expect("send");
        let reply = read_peer_message(&mut stream)
            .await
            .expect("read")
            .expect("message");
        match reply {
            PeerMessage::TransferResponse {
                allowed,
                reason,
                file_size,
                ..
            } => {
                assert_eq!(allowed, expected, "path {path}");
                assert_eq!(file_size, None, "path {path}");
                if !expected {
                    assert!(reason.is_some(), "path {path}");
                }
            }
            other => panic!("unexpected reply: {other:?}"),
        }
    }
}
