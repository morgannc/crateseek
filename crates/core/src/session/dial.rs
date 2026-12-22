use super::*;
use crate::peer::{dial_direct, dial_pierce};
use crateseek_protocol::{DistributedMessage, FileTransferInit, ServerRequest};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub(super) const FILE_DIAL_CONCURRENCY: usize = 8;

pub(super) enum DialEvent {
    DirectPeer {
        username: String,
        conn_type: ConnectionType,
        queued: Vec<PeerMessage>,
        result: Result<TcpStream, String>,
    },
    Pierce {
        username: String,
        conn_type: ConnectionType,
        result: Result<TcpStream, String>,
    },
    File {
        username: String,
        token: u32,
        result: Result<TcpStream, String>,
    },
    FilePierce {
        username: String,
        server_token: u32,
        result: Result<(TcpStream, u32), String>,
    },
    Parent {
        username: String,
        result: Result<TcpStream, String>,
    },
}

impl Session {
    pub(super) fn spawn_direct_peer_dial(
        &mut self,
        username: String,
        conn_type: ConnectionType,
        socket: SocketAddr,
        queued: Vec<PeerMessage>,
    ) {
        let key = (username.clone(), conn_type);
        self.pending_dials.insert(key);
        let tx = self.dial_tx.clone();
        let our_username = self.config.username.clone();
        let connect_timeout = self.config.connect_timeout;
        self.dial_tasks.spawn(async move {
            let result = dial_direct(socket, &our_username, conn_type, connect_timeout)
                .await
                .map_err(|err| err.to_string());
            let _ = tx
                .send(DialEvent::DirectPeer {
                    username,
                    conn_type,
                    queued,
                    result,
                })
                .await;
        });
    }

    pub(super) fn spawn_pierce_dial(
        &mut self,
        username: String,
        conn_type: ConnectionType,
        socket: SocketAddr,
        token: u32,
    ) {
        let key = (username.clone(), conn_type);
        self.pending_dials.insert(key);
        let tx = self.dial_tx.clone();
        let connect_timeout = self.config.connect_timeout;
        self.dial_tasks.spawn(async move {
            let result = dial_pierce(socket, token, connect_timeout)
                .await
                .map_err(|err| err.to_string());
            let _ = tx
                .send(DialEvent::Pierce {
                    username,
                    conn_type,
                    result,
                })
                .await;
        });
    }

    pub(super) fn spawn_file_dial(&mut self, username: String, token: u32, socket: SocketAddr) {
        let tx = self.dial_tx.clone();
        let our_username = self.config.username.clone();
        let connect_timeout = self.config.connect_timeout;
        let io_timeout = self.config.io_timeout;
        let semaphore = self.file_dial_semaphore.clone();
        self.dial_tasks.spawn(async move {
            let Ok(_permit) = semaphore.acquire_owned().await else {
                return;
            };
            let result = async {
                let mut stream =
                    dial_direct(socket, &our_username, ConnectionType::File, connect_timeout)
                        .await?;
                let init = FileTransferInit { token }.encode();
                let write_result = timeout(io_timeout, async {
                    stream.write_all(&init).await?;
                    stream.flush().await
                })
                .await
                .map_err(|_| CoreError::Timeout("file init"))?;
                write_result?;
                Ok::<_, CoreError>(stream)
            }
            .await
            .map_err(|err| err.to_string());
            let _ = tx
                .send(DialEvent::File {
                    username,
                    token,
                    result,
                })
                .await;
        });
    }

    pub(super) fn spawn_file_pierce_dial(
        &mut self,
        username: String,
        server_token: u32,
        socket: SocketAddr,
    ) {
        let tx = self.dial_tx.clone();
        let connect_timeout = self.config.connect_timeout;
        let io_timeout = self.config.io_timeout;
        let semaphore = self.file_dial_semaphore.clone();
        self.dial_tasks.spawn(async move {
            let Ok(_permit) = semaphore.acquire_owned().await else {
                return;
            };
            let result = async {
                let mut stream = dial_pierce(socket, server_token, connect_timeout).await?;
                let mut token_bytes = [0u8; 4];
                timeout(io_timeout, stream.read_exact(&mut token_bytes))
                    .await
                    .map_err(|_| CoreError::Timeout("file init"))??;
                let token = u32::from_le_bytes(token_bytes);
                Ok::<_, CoreError>((stream, token))
            }
            .await
            .map_err(|err| err.to_string());
            let _ = tx
                .send(DialEvent::FilePierce {
                    username,
                    server_token,
                    result,
                })
                .await;
        });
    }

    pub(super) fn spawn_parent_dial(&mut self, username: String, socket: SocketAddr) {
        let key = (username.clone(), ConnectionType::Distributed);
        self.pending_dials.insert(key);
        let tx = self.dial_tx.clone();
        let our_username = self.config.username.clone();
        let connect_timeout = self.config.connect_timeout;
        self.dial_tasks.spawn(async move {
            let result = dial_direct(
                socket,
                &our_username,
                ConnectionType::Distributed,
                connect_timeout,
            )
            .await
            .map_err(|err| err.to_string());
            let _ = tx.send(DialEvent::Parent { username, result }).await;
        });
    }

    pub(super) fn try_next_parent_dial(&mut self) {
        if self.parent.is_some() {
            return;
        }
        while let Some((username, addr)) = self.queued_parents.pop_front() {
            let key = (username.clone(), ConnectionType::Distributed);
            if self.pending_dials.contains(&key) || self.peers.contains_key(&key) {
                continue;
            }
            if self
                .parents
                .get(&username)
                .is_some_and(|info| info.level.is_some())
            {
                continue;
            }
            self.spawn_parent_dial(username, addr);
            return;
        }
    }

    pub(super) async fn handle_dial_event(
        &mut self,
        event: DialEvent,
    ) -> Result<Option<SessionEvent>, CoreError> {
        match event {
            DialEvent::DirectPeer {
                username,
                conn_type,
                mut queued,
                result,
            } => {
                self.handle_direct_peer_dial(username, conn_type, &mut queued, result)
                    .await
            }
            DialEvent::Pierce {
                username,
                conn_type,
                result,
            } => {
                let key = (username.clone(), conn_type);
                if !self.pending_dials.remove(&key) {
                    return Ok(None);
                }
                let Ok(stream) = result else {
                    return Ok(None);
                };
                if self.peers.contains_key(&key) {
                    return Ok(None);
                }
                self.register_peer(username.clone(), conn_type, stream);
                self.flush_pending_messages(&username, conn_type).await?;
                Ok(Some(SessionEvent::PeerConnected {
                    username,
                    connection_type: conn_type,
                }))
            }
            DialEvent::File {
                username,
                token,
                result,
            } => match result {
                Ok(stream) => Ok(Some(SessionEvent::FileConnection {
                    username,
                    token,
                    outgoing: true,
                    stream,
                })),
                Err(_) => self.fallback_file_indirect(username, token).await,
            },
            DialEvent::FilePierce {
                username,
                server_token,
                result,
            } => match result {
                Ok((stream, token)) => Ok(Some(SessionEvent::FileConnection {
                    username,
                    token,
                    outgoing: false,
                    stream,
                })),
                Err(_) => {
                    let message = ServerRequest::CantConnectToPeer {
                        username: username.clone(),
                        token: server_token,
                    };
                    if let Err(err) = self.send_server(message).await {
                        tracing::debug!(%err, username, "cant connect to peer send failed");
                    }
                    Ok(None)
                }
            },
            DialEvent::Parent { username, result } => {
                let key = (username.clone(), ConnectionType::Distributed);
                if !self.pending_dials.remove(&key) {
                    return Ok(None);
                }
                match result {
                    Ok(stream) => {
                        if self.parent.is_some() || self.peers.contains_key(&key) {
                            return Ok(None);
                        }
                        self.register_peer(username.clone(), ConnectionType::Distributed, stream);
                        self.send_distributed_to(
                            &key,
                            DistributedMessage::BranchLevel(self.branch_level),
                        )
                        .await?;
                        self.send_distributed_to(
                            &key,
                            DistributedMessage::BranchRoot(self.branch_root.clone()),
                        )
                        .await?;
                        self.queued_parents.clear();
                        Ok(Some(SessionEvent::PeerConnected {
                            username,
                            connection_type: ConnectionType::Distributed,
                        }))
                    }
                    Err(_) => {
                        self.try_next_parent_dial();
                        Ok(None)
                    }
                }
            }
        }
    }

    async fn handle_direct_peer_dial(
        &mut self,
        username: String,
        conn_type: ConnectionType,
        queued: &mut Vec<PeerMessage>,
        result: Result<TcpStream, String>,
    ) -> Result<Option<SessionEvent>, CoreError> {
        let key = (username.clone(), conn_type);
        if !self.pending_dials.remove(&key) {
            return Ok(None);
        }
        queued.extend(self.take_pending_address_queued(&username, conn_type));
        match result {
            Ok(stream) => {
                if self.peers.contains_key(&key) {
                    self.flush_queued(key, std::mem::take(queued)).await?;
                    return Ok(None);
                }
                self.register_peer(username.clone(), conn_type, stream);
                self.flush_queued(key, std::mem::take(queued)).await?;
                Ok(Some(SessionEvent::PeerConnected {
                    username,
                    connection_type: conn_type,
                }))
            }
            Err(_) => {
                if self.peers.contains_key(&key) {
                    return Ok(None);
                }
                let token = self.allocate_token();
                self.pending_indirect.insert(
                    token,
                    PendingIndirect {
                        username: username.clone(),
                        conn_type,
                        queued: std::mem::take(queued),
                        file_token: None,
                    },
                );
                self.send_server(ServerRequest::ConnectToPeer {
                    token,
                    username,
                    connection_type: conn_type,
                })
                .await?;
                Ok(None)
            }
        }
    }

    async fn fallback_file_indirect(
        &mut self,
        username: String,
        token: u32,
    ) -> Result<Option<SessionEvent>, CoreError> {
        let server_token = self.allocate_token();
        self.pending_indirect.insert(
            server_token,
            PendingIndirect {
                username: username.clone(),
                conn_type: ConnectionType::File,
                queued: Vec::new(),
                file_token: Some(token),
            },
        );
        let message = ServerRequest::ConnectToPeer {
            token: server_token,
            username: username.clone(),
            connection_type: ConnectionType::File,
        };
        if let Err(err) = self.send_server(message).await {
            self.pending_indirect.remove(&server_token);
            return Ok(Some(SessionEvent::FileConnectionFailed {
                username,
                token,
                reason: err.to_string(),
            }));
        }
        Ok(None)
    }
}
