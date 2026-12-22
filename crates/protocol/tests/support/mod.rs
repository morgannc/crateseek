use crateseek_protocol::*;
use std::net::Ipv4Addr;

pub fn shared_file(path: &str) -> SharedFile {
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

pub fn folder() -> ShareFolder {
    ShareFolder {
        path: "Music\\Album".to_owned(),
        files: vec![shared_file("track.mp3")],
    }
}

pub fn server_requests() -> Vec<ServerRequest> {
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
        ServerRequest::CantConnectToPeer {
            token: 13,
            username: "bob".to_owned(),
        },
        ServerRequest::BranchLevel(3),
        ServerRequest::BranchRoot("root".to_owned()),
    ]
}

pub fn server_responses() -> Vec<ServerResponse> {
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
        ServerResponse::CantConnectToPeer { token: 3 },
        ServerResponse::CheckPrivileges { seconds: 3600 },
    ]
}

pub fn peer_messages() -> Vec<PeerMessage> {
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

pub fn peer_init_messages() -> Vec<PeerInitMessage> {
    vec![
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
    ]
}

pub fn distributed_messages() -> Vec<DistributedMessage> {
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

pub type Rejector = fn(&[u8]) -> bool;

pub fn truncation_cases() -> Vec<(&'static str, Vec<u8>, Rejector)> {
    let mut cases: Vec<(&'static str, Vec<u8>, Rejector)> = Vec::new();
    for msg in server_requests() {
        let encoded = msg.encode().expect("encode");
        cases.push(("server request", encoded, |b| {
            ServerRequest::decode(b).is_err()
        }));
    }
    for index in [0usize, 1, 3, 4, 5, 6, 8, 9, 10] {
        let encoded = server_responses()[index].encode().expect("encode");
        cases.push(("server response", encoded, |b| {
            ServerResponse::decode(b).is_err()
        }));
    }
    for index in [0usize, 1, 2, 3, 5, 6, 7, 8, 11, 12, 13, 14, 15, 16, 17] {
        let encoded = peer_messages()[index].encode().expect("encode");
        cases.push(("peer message", encoded, |b| PeerMessage::decode(b).is_err()));
    }
    for msg in peer_init_messages() {
        let encoded = msg.encode().expect("encode");
        cases.push(("peer init", encoded, |b| {
            PeerInitMessage::decode(b).is_err()
        }));
    }
    for msg in distributed_messages().into_iter().take(5) {
        let encoded = msg.encode().expect("encode");
        cases.push(("distributed", encoded, |b| {
            DistributedMessage::decode(b).is_err()
        }));
    }
    cases.push(("file init", FileTransferInit { token: 77 }.encode(), |b| {
        FileTransferInit::decode(b).is_err()
    }));
    cases.push(("file offset", FileOffset { offset: 4096 }.encode(), |b| {
        FileOffset::decode(b).is_err()
    }));
    cases
}
