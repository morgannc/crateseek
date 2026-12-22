use super::*;
use crateseek_protocol::{
    ConnectToPeerResponse, FileTransferInit, ParentCandidate, PeerInitMessage, ServerResponse,
};
use std::net::{IpAddr, SocketAddr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

impl Session {
    pub(super) async fn handle_handshake(
        &mut self,
        handshake: IncomingHandshake,
    ) -> Result<Option<SessionEvent>, CoreError> {
        let IncomingHandshake::Ok(stream, message) = handshake else {
            return Ok(None);
        };
        match message {
            PeerInitMessage::PeerInit {
                username,
                connection_type,
                ..
            } => {
                if connection_type == ConnectionType::File {
                    let mut stream = stream;
                    let mut token_bytes = [0u8; 4];
                    if timeout(self.config.io_timeout, stream.read_exact(&mut token_bytes))
                        .await
                        .is_err()
                    {
                        return Ok(None);
                    }
                    let token = u32::from_le_bytes(token_bytes);
                    return Ok(Some(SessionEvent::FileConnection {
                        username,
                        token,
                        outgoing: false,
                        stream,
                    }));
                }
                let key = (username.clone(), connection_type);
                self.register_peer(username.clone(), connection_type, stream);
                if connection_type == ConnectionType::Distributed {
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
                } else {
                    self.flush_pending_messages(&username, connection_type)
                        .await?;
                }
                Ok(Some(SessionEvent::PeerConnected {
                    username,
                    connection_type,
                }))
            }
            PeerInitMessage::PierceFireWall { token } => {
                let Some(pending) = self.pending_indirect.remove(&token) else {
                    return Ok(None);
                };
                if pending.conn_type == ConnectionType::File {
                    let Some(file_token) = pending.file_token else {
                        return Ok(None);
                    };
                    let mut stream = stream;
                    let init = FileTransferInit { token: file_token }.encode();
                    let write = timeout(self.config.io_timeout, async {
                        stream.write_all(&init).await?;
                        stream.flush().await
                    })
                    .await;
                    return match write {
                        Ok(Ok(())) => Ok(Some(SessionEvent::FileConnection {
                            username: pending.username,
                            token: file_token,
                            outgoing: true,
                            stream,
                        })),
                        Ok(Err(err)) => Ok(Some(SessionEvent::FileConnectionFailed {
                            username: pending.username,
                            token: file_token,
                            reason: err.to_string(),
                        })),
                        Err(_) => Ok(Some(SessionEvent::FileConnectionFailed {
                            username: pending.username,
                            token: file_token,
                            reason: "file init timeout".to_owned(),
                        })),
                    };
                }
                let key = (pending.username.clone(), pending.conn_type);
                self.register_peer(pending.username.clone(), pending.conn_type, stream);
                self.flush_queued(key, pending.queued).await?;
                Ok(Some(SessionEvent::PeerConnected {
                    username: pending.username,
                    connection_type: pending.conn_type,
                }))
            }
        }
    }

    pub(super) async fn handle_server_response(
        &mut self,
        msg: ServerResponse,
    ) -> Result<Option<SessionEvent>, CoreError> {
        match msg {
            ServerResponse::PeerAddress(addr) => {
                let pending_peer = self.pending_address.remove(&addr.username);
                let Ok(port) = u16::try_from(addr.port) else {
                    return Ok(None);
                };
                let socket = SocketAddr::new(IpAddr::V4(addr.ip), port);
                if let Some(pending) = pending_peer {
                    let key = (addr.username.clone(), pending.conn_type);
                    if self.pending_dials.contains(&key) {
                        self.pending_address.insert(addr.username.clone(), pending);
                    } else {
                        self.spawn_direct_peer_dial(
                            addr.username.clone(),
                            pending.conn_type,
                            socket,
                            pending.queued,
                        );
                    }
                }
                let file_tokens: Vec<u32> = self
                    .pending_file
                    .get_mut(&addr.username)
                    .map(|queue| queue.drain(..).collect())
                    .unwrap_or_default();
                if !file_tokens.is_empty() {
                    self.pending_file.remove(&addr.username);
                }
                for token in file_tokens {
                    self.spawn_file_dial(addr.username.clone(), token, socket);
                }
                Ok(None)
            }
            ServerResponse::ConnectToPeer(conn) => self.handle_connect_to_peer(conn).await,
            ServerResponse::SearchRequest {
                username,
                token,
                query,
            } => {
                if let Some(response) =
                    self.shares
                        .search_response(&self.config.username, token, &query)
                {
                    self.send_or_queue_peer(
                        &username,
                        ConnectionType::Peer,
                        PeerMessage::FileSearchResponse(response),
                    )
                    .await?;
                }
                Ok(None)
            }
            ServerResponse::Relogged => Err(CoreError::LoggedInElsewhere),
            ServerResponse::EmbeddedMessage {
                distrib_code,
                distrib_payload,
            } => {
                self.handle_server_embedded(distrib_code, distrib_payload)
                    .await
            }
            ServerResponse::PossibleParents(candidates) => {
                self.handle_possible_parents(candidates);
                Ok(None)
            }
            ServerResponse::CantConnectToPeer { token } => {
                let Some(pending) = self.pending_indirect.remove(&token) else {
                    return Ok(None);
                };
                if pending.conn_type == ConnectionType::File {
                    let Some(file_token) = pending.file_token else {
                        return Ok(None);
                    };
                    return Ok(Some(SessionEvent::FileConnectionFailed {
                        username: pending.username,
                        token: file_token,
                        reason: "peer could not connect".to_owned(),
                    }));
                }
                Ok(Some(SessionEvent::PeerConnectFailed {
                    username: pending.username,
                }))
            }
            ServerResponse::CheckPrivileges { .. } => Ok(None),
            ServerResponse::Login(_) => Err(CoreError::UnexpectedServerMessage("login")),
        }
    }

    pub(super) async fn handle_connect_to_peer(
        &mut self,
        conn: ConnectToPeerResponse,
    ) -> Result<Option<SessionEvent>, CoreError> {
        let Ok(port) = u16::try_from(conn.port) else {
            if conn.connection_type == ConnectionType::File {
                let message = ServerRequest::CantConnectToPeer {
                    username: conn.username.clone(),
                    token: conn.token,
                };
                if let Err(err) = self.send_server(message).await {
                    tracing::debug!(%err, username = %conn.username, "cant connect send failed");
                }
            }
            return Ok(None);
        };
        let socket = SocketAddr::new(IpAddr::V4(conn.ip), port);
        if conn.connection_type == ConnectionType::File {
            self.spawn_file_pierce_dial(conn.username, conn.token, socket);
            return Ok(None);
        }
        let key = (conn.username.clone(), conn.connection_type);
        if !self.pending_dials.contains(&key) {
            self.spawn_pierce_dial(conn.username, conn.connection_type, socket, conn.token);
        }
        Ok(None)
    }

    pub(super) fn handle_possible_parents(&mut self, candidates: Vec<ParentCandidate>) {
        for candidate in candidates {
            let Ok(port) = u16::try_from(candidate.port) else {
                continue;
            };
            let addr = SocketAddr::new(IpAddr::V4(candidate.ip), port);
            let entry = self
                .parents
                .entry(candidate.username.clone())
                .or_insert(ParentInfo {
                    addr: Some(addr),
                    level: None,
                    root: None,
                });
            entry.addr = Some(addr);
            if self.parent.is_none()
                && candidate.username != self.config.username
                && !self
                    .queued_parents
                    .iter()
                    .any(|(name, _)| name == &candidate.username)
            {
                self.queued_parents.push_back((candidate.username, addr));
            }
        }
        if self.parent.is_some() {
            self.queued_parents.clear();
            return;
        }
        self.try_next_parent_dial();
    }
}
