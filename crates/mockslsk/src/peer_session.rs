use crate::distributed::handle_distributed_session;
use crate::path::{find_shared_file, full_virtual_path, normalize_folders, normalize_virtual_path};
use crate::peer::MockPeerConfig;
use crate::transfer::upload_to_client;
use crateseek_protocol::{
    ConnectionType, DistributedMessage, FileSearchResponse, FolderContentsResponse,
    PeerInitMessage, PeerMessage, ShareFolder, SharedFile, SharedFileListResponse,
    TransferDirection, UserInfoResponse, read_peer_init, read_peer_message, write_peer_init,
    write_peer_message,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

pub(crate) struct PendingIndirect {
    pub(crate) response: FileSearchResponse,
    pub(crate) client_addr: SocketAddr,
}

pub(crate) async fn send_direct_response(
    config: MockPeerConfig,
    searcher_addr: SocketAddr,
    response: FileSearchResponse,
    received: Arc<Mutex<Vec<PeerMessage>>>,
) {
    if !config.delay.is_zero() {
        sleep(config.delay).await;
    }
    let Ok(mut stream) = TcpStream::connect(searcher_addr).await else {
        return;
    };
    let init = PeerInitMessage::PeerInit {
        username: config.username.clone(),
        connection_type: ConnectionType::Peer,
        token: 0,
    };
    if write_peer_init(&mut stream, &init).await.is_err() {
        return;
    }
    if write_peer_message(&mut stream, &PeerMessage::FileSearchResponse(response))
        .await
        .is_err()
    {
        return;
    }
    handle_peer_session(stream, config, received, Some(searcher_addr)).await;
}

pub(crate) async fn handle_incoming_connection(
    mut stream: TcpStream,
    config: MockPeerConfig,
    pending: Arc<Mutex<HashMap<u32, PendingIndirect>>>,
    received: Arc<Mutex<Vec<PeerMessage>>>,
    received_distributed: Arc<Mutex<Vec<DistributedMessage>>>,
) {
    let init = match timeout(Duration::from_secs(5), read_peer_init(&mut stream)).await {
        Ok(Ok(Some(init))) => init,
        _ => return,
    };
    match init {
        PeerInitMessage::PierceFireWall { token } => {
            let entry = match pending.lock() {
                Ok(mut guard) => guard.remove(&token),
                Err(_) => None,
            };
            let Some(entry) = entry else { return };
            if !config.delay.is_zero() {
                sleep(config.delay).await;
            }
            if write_peer_message(
                &mut stream,
                &PeerMessage::FileSearchResponse(entry.response),
            )
            .await
            .is_err()
            {
                return;
            }
            handle_peer_session(stream, config, received, Some(entry.client_addr)).await;
        }
        PeerInitMessage::PeerInit {
            connection_type: ConnectionType::Peer,
            ..
        } => {
            handle_peer_session(stream, config, received, None).await;
        }
        PeerInitMessage::PeerInit {
            connection_type: ConnectionType::Distributed,
            ..
        } => {
            handle_distributed_session(stream, config, received_distributed).await;
        }
        _ => {}
    }
}

async fn handle_peer_session(
    mut stream: TcpStream,
    config: MockPeerConfig,
    received: Arc<Mutex<Vec<PeerMessage>>>,
    client_addr: Option<SocketAddr>,
) {
    let mut pending_uploads: HashMap<u32, (String, u64)> = HashMap::new();
    loop {
        let message = match timeout(Duration::from_secs(30), read_peer_message(&mut stream)).await {
            Ok(Ok(Some(message))) => message,
            _ => break,
        };
        if let Ok(mut guard) = received.lock() {
            guard.push(message.clone());
        }
        if !config.delay.is_zero() {
            sleep(config.delay).await;
        }
        if let PeerMessage::TransferResponse { token, allowed, .. } = &message
            && let Some((path, size)) = pending_uploads.remove(token)
        {
            if *allowed && let Some(addr) = client_addr {
                let config_clone = config.clone();
                let token = *token;
                tokio::spawn(async move {
                    upload_to_client(config_clone, addr, token, &path, size).await;
                });
            }
            continue;
        }
        let replies = responses_for(&config, &message);
        for reply in &replies {
            if let PeerMessage::TransferRequest {
                direction: TransferDirection::Upload,
                token,
                path,
                file_size,
            } = reply
            {
                pending_uploads.insert(*token, (path.clone(), file_size.unwrap_or(0)));
            }
            if write_peer_message(&mut stream, reply).await.is_err() {
                return;
            }
        }
    }
}

pub(crate) fn build_search_response(
    config: &MockPeerConfig,
    token: u32,
    query: &str,
) -> Option<FileSearchResponse> {
    let included: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .filter(|term| !term.starts_with('-'))
        .map(|term| term.trim_start_matches('*').to_owned())
        .filter(|term| !term.is_empty())
        .collect();
    let excluded: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .filter_map(|term| term.strip_prefix('-'))
        .map(|term| term.trim_start_matches('*').to_owned())
        .filter(|term| !term.is_empty())
        .collect();
    if included.is_empty() {
        return None;
    }
    let mut files = Vec::new();
    for folder in &config.shares {
        for file in &folder.files {
            let Some(path) = full_virtual_path(&folder.path, &file.path) else {
                continue;
            };
            let haystack = path.to_lowercase();
            if excluded.iter().any(|term| haystack.contains(term)) {
                continue;
            }
            if included.iter().all(|term| haystack.contains(term)) {
                let mut matched = file.clone();
                matched.path = path;
                files.push(matched);
            }
        }
    }
    if files.is_empty() {
        return None;
    }
    Some(FileSearchResponse {
        username: config.username.clone(),
        token,
        public_files: files,
        slot_available: true,
        upload_speed: 1000,
        queued_uploads: 0,
        unknown: 0,
        private_files: Vec::new(),
    })
}

fn find_file<'a>(config: &'a MockPeerConfig, path: &str) -> Option<&'a SharedFile> {
    find_shared_file(&config.shares, path).map(|(file, _)| file)
}

fn responses_for(config: &MockPeerConfig, message: &PeerMessage) -> Vec<PeerMessage> {
    match message {
        PeerMessage::GetShareFileList => vec![PeerMessage::SharedFileListResponse(
            SharedFileListResponse {
                public_folders: normalize_folders(&config.shares),
                private_folders: Vec::new(),
                unknown: 0,
            },
        )],
        PeerMessage::FolderContentsRequest { token, folder } => {
            let folders: Vec<ShareFolder> = normalize_virtual_path(folder)
                .map(|requested| {
                    normalize_folders(&config.shares)
                        .into_iter()
                        .filter(|share| share.path == requested)
                        .collect()
                })
                .unwrap_or_default();
            vec![PeerMessage::FolderContentsResponse(
                FolderContentsResponse {
                    token: *token,
                    folder_path: folder.clone(),
                    folders,
                },
            )]
        }
        PeerMessage::UserInfoRequest => vec![PeerMessage::UserInfoResponse(UserInfoResponse {
            description: "mock peer".to_owned(),
            picture: None,
            upload_slots: 1,
            queued_uploads: 0,
            slot_available: true,
            upload_permission: Some(1),
        })],
        PeerMessage::QueueUpload { path } => {
            if let Some(reason) = &config.upload_denied_reason {
                return vec![PeerMessage::UploadDenied {
                    path: path.clone(),
                    reason: reason.clone(),
                }];
            }
            if config.upload_failed {
                return vec![PeerMessage::UploadFailed { path: path.clone() }];
            }
            let mut replies = vec![PeerMessage::PlaceInQueueResponse {
                path: path.clone(),
                place: config.queue_place,
            }];
            if config.auto_transfer {
                let size = find_file(config, path).map(|file| file.size).unwrap_or(0);
                replies.push(PeerMessage::TransferRequest {
                    direction: TransferDirection::Upload,
                    token: 1000,
                    path: path.clone(),
                    file_size: Some(size),
                });
            }
            replies
        }
        PeerMessage::TransferRequest {
            direction,
            token,
            path,
            ..
        } => match direction {
            TransferDirection::Download => vec![PeerMessage::TransferResponse {
                token: *token,
                allowed: false,
                reason: Some("Queued".to_owned()),
                file_size: None,
            }],
            TransferDirection::Upload => {
                if let Some(reason) = &config.upload_denied_reason {
                    vec![PeerMessage::TransferResponse {
                        token: *token,
                        allowed: false,
                        reason: Some(reason.clone()),
                        file_size: None,
                    }]
                } else if find_file(config, path).is_some() {
                    vec![PeerMessage::TransferResponse {
                        token: *token,
                        allowed: true,
                        reason: None,
                        file_size: None,
                    }]
                } else {
                    vec![PeerMessage::TransferResponse {
                        token: *token,
                        allowed: false,
                        reason: Some("File not shared.".to_owned()),
                        file_size: None,
                    }]
                }
            }
        },
        PeerMessage::PlaceInQueueRequest { path } => {
            vec![PeerMessage::PlaceInQueueResponse {
                path: path.clone(),
                place: config.queue_place,
            }]
        }
        _ => Vec::new(),
    }
}
