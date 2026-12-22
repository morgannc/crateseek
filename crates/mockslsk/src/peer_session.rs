use crate::peer::MockPeerConfig;
use crateseek_protocol::{
    ConnectionType, FileOffset, FileSearchResponse, FileTransferInit, FolderContentsResponse,
    PeerInitMessage, PeerMessage, ShareFolder, SharedFile, SharedFileListResponse,
    TransferDirection, UserInfoResponse, read_peer_init, read_peer_message, write_peer_init,
    write_peer_message,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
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

async fn upload_to_client(
    config: MockPeerConfig,
    client_addr: SocketAddr,
    token: u32,
    virtual_path: &str,
    size: u64,
) {
    let Some(source) = config.file_sources.get(virtual_path).cloned() else {
        return;
    };
    let Ok(mut stream) = TcpStream::connect(client_addr).await else {
        return;
    };
    let init = PeerInitMessage::PeerInit {
        username: config.username.clone(),
        connection_type: ConnectionType::File,
        token: 0,
    };
    if write_peer_init(&mut stream, &init).await.is_err() {
        return;
    }
    if stream
        .write_all(&FileTransferInit { token }.encode())
        .await
        .is_err()
    {
        return;
    }
    let mut offset_bytes = [0u8; 8];
    if timeout(Duration::from_secs(5), stream.read_exact(&mut offset_bytes))
        .await
        .is_err()
    {
        return;
    }
    let Ok(offset) = FileOffset::decode(&offset_bytes) else {
        return;
    };
    let Ok(mut file) = tokio::fs::File::open(&source).await else {
        return;
    };
    if offset.offset > 0 {
        use tokio::io::AsyncSeekExt;
        if file
            .seek(std::io::SeekFrom::Start(offset.offset))
            .await
            .is_err()
        {
            return;
        }
    }
    let interrupt = config
        .interrupt_after
        .filter(|_| !config.interrupt_used.swap(true, Ordering::SeqCst));
    let mut remaining = size.saturating_sub(offset.offset);
    let mut sent: u64 = 0;
    let mut buffer = vec![0u8; 16 * 1024];
    while remaining > 0 {
        let want = usize::try_from(remaining.min(buffer.len() as u64)).unwrap_or(buffer.len());
        let Ok(read) = file.read(&mut buffer[..want]).await else {
            break;
        };
        if read == 0 {
            break;
        }
        let mut chunk = &buffer[..read];
        if let Some(limit) = interrupt {
            let allowed = limit.saturating_sub(sent);
            if allowed == 0 {
                let _ = stream.shutdown().await;
                return;
            }
            if (read as u64) > allowed {
                chunk = &buffer[..usize::try_from(allowed).unwrap_or(0)];
            }
        }
        if stream.write_all(chunk).await.is_err() {
            return;
        }
        sent += chunk.len() as u64;
        remaining -= chunk.len() as u64;
        if let Some(limit) = interrupt
            && sent >= limit
        {
            let _ = stream.flush().await;
            let _ = stream.shutdown().await;
            return;
        }
    }
    let _ = stream.flush().await;
    let _ = stream.shutdown().await;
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
            let haystack = format!("{}\\{}", folder.path, file.path).to_lowercase();
            if excluded.iter().any(|term| haystack.contains(term)) {
                continue;
            }
            if included.iter().all(|term| haystack.contains(term)) {
                files.push(file.clone());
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
    config
        .shares
        .iter()
        .flat_map(|folder| folder.files.iter())
        .find(|file| file.path == path)
}

fn responses_for(config: &MockPeerConfig, message: &PeerMessage) -> Vec<PeerMessage> {
    match message {
        PeerMessage::GetShareFileList => vec![PeerMessage::SharedFileListResponse(
            SharedFileListResponse {
                public_folders: config.shares.clone(),
                private_folders: Vec::new(),
                unknown: 0,
            },
        )],
        PeerMessage::FolderContentsRequest { token, folder } => {
            let folders: Vec<ShareFolder> = config
                .shares
                .iter()
                .filter(|share| share.path == *folder)
                .cloned()
                .collect();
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
                } else {
                    let file_size = find_file(config, path).map(|file| file.size);
                    vec![PeerMessage::TransferResponse {
                        token: *token,
                        allowed: true,
                        reason: None,
                        file_size,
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
