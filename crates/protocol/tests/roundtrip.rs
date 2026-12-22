use crateseek_protocol::*;
use proptest::prelude::*;
use std::net::Ipv4Addr;
use tokio::io::AsyncWriteExt;

fn shared_file(path: &str) -> SharedFile {
    SharedFile {
        path: path.to_owned(),
        size: 1234,
        extension: String::new(),
        attributes: vec![
            FileAttribute {
                code: 0,
                value: 320,
            },
            FileAttribute {
                code: 1,
                value: 180,
            },
        ],
    }
}

fn folder() -> ShareFolder {
    ShareFolder {
        path: "Music\\Album".to_owned(),
        files: vec![shared_file("track.mp3")],
    }
}

fn server_requests() -> Vec<ServerRequest> {
    vec![
        ServerRequest::Login(LoginRequest::new("alice", "secret")),
        ServerRequest::SetWaitPort(2234),
        ServerRequest::GetPeerAddress("bob".to_owned()),
        ServerRequest::ConnectToPeer {
            token: 7,
            username: "bob".to_owned(),
            connection_type: ConnectionType::Peer,
        },
        ServerRequest::FileSearch {
            token: 9,
            query: "artist - track".to_owned(),
        },
        ServerRequest::UserSearch {
            username: "bob".to_owned(),
            token: 11,
            query: "flac".to_owned(),
        },
        ServerRequest::HaveNoParent(true),
        ServerRequest::AcceptChildren(false),
        ServerRequest::BranchLevel(3),
        ServerRequest::BranchRoot("root".to_owned()),
    ]
}

fn server_responses() -> Vec<ServerResponse> {
    vec![
        ServerResponse::Login(LoginResponse::Accepted {
            motd: "welcome".to_owned(),
            ip: Ipv4Addr::new(127, 0, 0, 1),
            checksum: login_checksum("alice", "secret"),
            supporter: true,
        }),
        ServerResponse::Login(LoginResponse::Rejected {
            reason: "INVALIDPASS".to_owned(),
            detail: None,
        }),
        ServerResponse::Login(LoginResponse::Rejected {
            reason: "INVALIDUSERNAME".to_owned(),
            detail: Some("Nick too long.".to_owned()),
        }),
        ServerResponse::PeerAddress(PeerAddress {
            username: "bob".to_owned(),
            ip: Ipv4Addr::new(10, 1, 2, 3),
            port: 2234,
            obfuscation_type: 1,
            obfuscated_port: 2235,
        }),
        ServerResponse::ConnectToPeer(ConnectToPeerResponse {
            username: "bob".to_owned(),
            connection_type: ConnectionType::Peer,
            ip: Ipv4Addr::new(10, 1, 2, 3),
            port: 2234,
            token: 42,
            privileged: true,
            obfuscation_type: 0,
            obfuscated_port: 0,
        }),
        ServerResponse::SearchRequest {
            username: "carol".to_owned(),
            token: 5,
            query: "jazz".to_owned(),
        },
        ServerResponse::Relogged,
        ServerResponse::EmbeddedMessage {
            distrib_code: 3,
            distrib_payload: vec![49, 0, 0, 0, 5, 0, 0, 0, b'a', b'b', b'c', b'd', b'e'],
        },
        ServerResponse::PossibleParents(vec![ParentCandidate {
            username: "parent".to_owned(),
            ip: Ipv4Addr::new(192, 168, 1, 2),
            port: 2234,
        }]),
        ServerResponse::CantConnectToPeer {
            token: 3,
            username: "bob".to_owned(),
        },
        ServerResponse::CheckPrivileges { seconds: 3600 },
    ]
}

fn peer_messages() -> Vec<PeerMessage> {
    let file = shared_file("Music\\Album\\track.mp3");
    vec![
        PeerMessage::GetShareFileList,
        PeerMessage::SharedFileListResponse(SharedFileListResponse {
            public_folders: vec![folder()],
            private_folders: vec![ShareFolder {
                path: "Private".to_owned(),
                files: vec![shared_file("secret.mp3")],
            }],
            unknown: 0,
        }),
        PeerMessage::FileSearchResponse(FileSearchResponse {
            username: "bob".to_owned(),
            token: 5,
            public_files: vec![file.clone()],
            slot_available: true,
            upload_speed: 5000,
            queued_uploads: 2,
            unknown: 0,
            private_files: vec![file],
        }),
        PeerMessage::UserInfoRequest,
        PeerMessage::UserInfoResponse(UserInfoResponse {
            description: "hello".to_owned(),
            picture: Some(vec![1, 2, 3]),
            upload_slots: 3,
            queued_uploads: 1,
            slot_available: false,
            upload_permission: Some(1),
        }),
        PeerMessage::FolderContentsRequest {
            token: 8,
            folder: "Music\\Album".to_owned(),
        },
        PeerMessage::FolderContentsResponse(FolderContentsResponse {
            token: 8,
            folder_path: "Music\\Album".to_owned(),
            folders: vec![folder()],
        }),
        PeerMessage::TransferRequest {
            direction: TransferDirection::Upload,
            token: 12,
            path: "Music\\Album\\track.mp3".to_owned(),
            file_size: Some(1234),
        },
        PeerMessage::TransferRequest {
            direction: TransferDirection::Download,
            token: 12,
            path: "Music\\Album\\track.mp3".to_owned(),
            file_size: None,
        },
        PeerMessage::TransferResponse {
            token: 12,
            allowed: true,
            reason: None,
            file_size: Some(1234),
        },
        PeerMessage::TransferResponse {
            token: 12,
            allowed: true,
            reason: None,
            file_size: None,
        },
        PeerMessage::TransferResponse {
            token: 12,
            allowed: false,
            reason: Some("Queued".to_owned()),
            file_size: None,
        },
        PeerMessage::QueueUpload {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
        PeerMessage::PlaceInQueueResponse {
            path: "Music\\Album\\track.mp3".to_owned(),
            place: 4,
        },
        PeerMessage::UploadFailed {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
        PeerMessage::UploadDenied {
            path: "Music\\Album\\track.mp3".to_owned(),
            reason: "File not shared.".to_owned(),
        },
        PeerMessage::PlaceInQueueRequest {
            path: "Music\\Album\\track.mp3".to_owned(),
        },
        PeerMessage::UploadQueueNotification,
    ]
}

fn distributed_messages() -> Vec<DistributedMessage> {
    vec![
        DistributedMessage::Ping,
        DistributedMessage::Search(DistributedSearch::new("carol", 9, "rock")),
        DistributedMessage::BranchLevel(2),
        DistributedMessage::BranchRoot("root".to_owned()),
        DistributedMessage::ChildDepth(1),
        DistributedMessage::EmbeddedMessage {
            distrib_code: 3,
            distrib_payload: vec![1, 2, 3],
        },
    ]
}

#[test]
fn roundtrip_server_requests() {
    for msg in server_requests() {
        let encoded = msg.encode().expect("encode");
        let decoded = ServerRequest::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_server_responses() {
    for msg in server_responses() {
        let encoded = msg.encode().expect("encode");
        let decoded = ServerResponse::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_peer_messages() {
    for msg in peer_messages() {
        let encoded = msg.encode().expect("encode");
        let decoded = PeerMessage::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_peer_init_messages() {
    let messages = [
        PeerInitMessage::PierceFireWall { token: 99 },
        PeerInitMessage::PeerInit {
            username: "alice".to_owned(),
            connection_type: ConnectionType::Peer,
            token: 0,
        },
        PeerInitMessage::PeerInit {
            username: "bob".to_owned(),
            connection_type: ConnectionType::Distributed,
            token: 0,
        },
        PeerInitMessage::PeerInit {
            username: "carol".to_owned(),
            connection_type: ConnectionType::File,
            token: 0,
        },
    ];
    for msg in messages {
        let encoded = msg.encode().expect("encode");
        let decoded = PeerInitMessage::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_distributed_messages() {
    for msg in distributed_messages() {
        let encoded = msg.encode().expect("encode");
        let decoded = DistributedMessage::decode(&encoded).expect("decode");
        assert_eq!(decoded, msg);
    }
}

#[test]
fn roundtrip_file_messages() {
    let init = FileTransferInit { token: 77 };
    assert_eq!(
        FileTransferInit::decode(&init.encode()).expect("decode"),
        init
    );
    let offset = FileOffset { offset: 4096 };
    assert_eq!(
        FileOffset::decode(&offset.encode()).expect("decode"),
        offset
    );
}

#[test]
fn truncated_messages_are_rejected() {
    type Rejector = fn(&[u8]) -> bool;
    let cases: Vec<(&str, Vec<u8>, Rejector)> = vec![
        ("server", server_requests()[0].encode().unwrap(), |b| {
            ServerRequest::decode(b).is_err()
        }),
        ("response", server_responses()[0].encode().unwrap(), |b| {
            ServerResponse::decode(b).is_err()
        }),
        ("peer", peer_messages()[2].encode().unwrap(), |b| {
            PeerMessage::decode(b).is_err()
        }),
        (
            "distributed",
            distributed_messages()[1].encode().unwrap(),
            |b| DistributedMessage::decode(b).is_err(),
        ),
    ];
    for (name, encoded, rejects) in cases {
        for len in 0..encoded.len() {
            assert!(
                rejects(&encoded[..len]),
                "{name} accepted truncated prefix of length {len}"
            );
        }
    }
}

#[test]
fn malformed_fields_are_rejected() {
    assert!(matches!(
        ServerRequest::decode(&[3, 0, 0, 0, 16, 0, 0, 0]),
        Err(ProtocolError::UnexpectedEof)
    ));
    assert!(matches!(
        ServerRequest::decode(&[3, 0, 0, 0, 255, 255, 255, 255]),
        Err(ProtocolError::FieldTooLarge { .. })
    ));
    assert!(PeerMessage::decode(&[9, 0, 0, 0, 0, 1, 2, 3]).is_err());
    assert!(matches!(
        DistributedMessage::decode(&[3, 0, 0, 0, 0, 0, 0, 0]),
        Err(ProtocolError::InvalidDistributedIdentifier(0))
    ));
    assert!(matches!(
        PeerInitMessage::decode(&[2, 0, 0, 0]),
        Err(ProtocolError::UnknownCode { .. })
    ));
    assert!(matches!(
        FileOffset::decode(&[1, 2, 3]),
        Err(ProtocolError::InvalidFrameLength(3))
    ));
}

#[tokio::test]
async fn framing_rejects_oversized_and_handles_eof() {
    let (mut client, mut server) = tokio::io::duplex(64);
    let oversized = ((MAX_FRAME_SIZE as u32) + 1).to_le_bytes();
    client.write_all(&oversized).await.unwrap();
    let err = read_raw_frame(&mut server, 1).await.unwrap_err();
    assert!(matches!(err, ProtocolError::FrameTooLarge { .. }));

    let (mut client, mut server) = tokio::io::duplex(64);
    client.shutdown().await.unwrap();
    assert!(read_server_response(&mut server).await.unwrap().is_none());
}

#[tokio::test]
async fn framing_roundtrip_stream() {
    let (mut client, mut server) = tokio::io::duplex(4096);
    let msg = ServerRequest::FileSearch {
        token: 1,
        query: "test".to_owned(),
    };
    let sent = msg.clone();
    let writer = tokio::spawn(async move {
        write_server_request(&mut client, &sent).await.unwrap();
        client.shutdown().await.unwrap();
    });
    let received = read_server_request(&mut server).await.unwrap();
    writer.await.unwrap();
    assert_eq!(received, Some(msg));
}

proptest! {
    #[test]
    fn random_bytes_never_panic(data in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = ServerRequest::decode(&data);
        let _ = ServerResponse::decode(&data);
        let _ = PeerMessage::decode(&data);
        let _ = PeerInitMessage::decode(&data);
        let _ = DistributedMessage::decode(&data);
        let _ = FileTransferInit::decode(&data);
        let _ = FileOffset::decode(&data);
    }

    #[test]
    fn truncated_login_requests_are_rejected(user in "[a-z]{1,20}", pass in "[a-z]{1,20}", cut in 0usize..200) {
        let encoded = ServerRequest::Login(LoginRequest::new(user, pass)).encode().unwrap();
        let len = cut.min(encoded.len().saturating_sub(1));
        prop_assert!(ServerRequest::decode(&encoded[..len]).is_err());
    }

    #[test]
    fn unknown_codes_are_rejected(code in 100002u32..u32::MAX) {
        let mut body = code.to_le_bytes().to_vec();
        body.extend_from_slice(&[0u8; 16]);
        prop_assert!(ServerResponse::decode(&body).is_err());
        prop_assert!(ServerRequest::decode(&body).is_err());
    }

    #[test]
    fn invalid_bools_are_rejected(value in 2u8..=255) {
        let mut body = ServerResponse::encode(&ServerResponse::Login(LoginResponse::Accepted {
            motd: String::new(),
            ip: Ipv4Addr::LOCALHOST,
            checksum: String::new(),
            supporter: false,
        })).unwrap();
        body[4] = value;
        prop_assert!(ServerResponse::decode(&body).is_err());
    }

    #[test]
    fn oversized_frame_lengths_are_rejected(len in (MAX_FRAME_SIZE as u32 + 1)..=u32::MAX) {
        let data = len.to_le_bytes();
        let mut slice: &[u8] = &data;
        let fut = read_raw_frame(&mut slice, 1);
        let result = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(fut);
        prop_assert!(result.is_err());
    }

    #[test]
    fn oversized_length_fields_are_rejected(len in (MAX_STRING_SIZE as u32 + 1)..=u32::MAX) {
        let mut body = vec![3, 0, 0, 0];
        body.extend_from_slice(&len.to_le_bytes());
        let result = ServerRequest::decode(&body);
        prop_assert!(result.is_err());
    }

    #[test]
    fn malicious_counts_are_rejected(count in 1_000_001u32..=u32::MAX) {
        let mut body = vec![102, 0, 0, 0];
        body.extend_from_slice(&count.to_le_bytes());
        let result = ServerResponse::decode(&body);
        prop_assert!(result.is_err());
    }
}
