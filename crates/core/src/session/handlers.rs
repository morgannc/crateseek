use super::*;
use crate::peer::{dial_direct, dial_pierce};
use crateseek_protocol::{
    ConnectToPeerResponse, DistributedMessage, ParentCandidate, PeerInitMessage, ServerRequest,
    ServerResponse,
};
use std::collections::VecDeque;
use std::net::SocketAddr;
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
                    return Ok(None);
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
                let mut events = VecDeque::new();
                if let Some(pending) = pending_peer {
                    match dial_direct(
                        socket,
                        &self.config.username,
                        pending.conn_type,
                        self.config.connect_timeout,
                    )
                    .await
                    {
                        Ok(stream) => {
                            let key = (addr.username.clone(), pending.conn_type);
                            self.register_peer(addr.username.clone(), pending.conn_type, stream);
                            self.flush_queued(key, pending.queued).await?;
                            events.push_back(SessionEvent::PeerConnected {
                                username: addr.username.clone(),
                                connection_type: pending.conn_type,
                            });
                        }
                        Err(_) => {
                            let token = self.allocate_token();
                            self.pending_indirect.insert(
                                token,
                                PendingIndirect {
                                    username: addr.username.clone(),
                                    conn_type: pending.conn_type,
                                    queued: pending.queued,
                                },
                            );
                            self.send_server(ServerRequest::ConnectToPeer {
                                token,
                                username: addr.username.clone(),
                                connection_type: pending.conn_type,
                            })
                            .await?;
                        }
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
                    match dial_direct(
                        socket,
                        &self.config.username,
                        ConnectionType::File,
                        self.config.connect_timeout,
                    )
                    .await
                    {
                        Ok(mut stream) => {
                            let init = crateseek_protocol::FileTransferInit { token };
                            let write_result =
                                timeout(self.config.io_timeout, stream.write_all(&init.encode()))
                                    .await;
                            let ok = match write_result {
                                Ok(Ok(())) => stream.flush().await.is_ok(),
                                _ => false,
                            };
                            if ok {
                                events.push_back(SessionEvent::FileConnection {
                                    username: addr.username.clone(),
                                    token,
                                    outgoing: true,
                                    stream,
                                });
                            } else {
                                events.push_back(SessionEvent::FileConnectionFailed {
                                    username: addr.username.clone(),
                                    token,
                                    reason: "failed to send file init".to_owned(),
                                });
                            }
                        }
                        Err(err) => {
                            events.push_back(SessionEvent::FileConnectionFailed {
                                username: addr.username.clone(),
                                token,
                                reason: err.to_string(),
                            });
                        }
                    }
                }
                if let Some(first) = events.pop_front() {
                    self.queued_events.extend(events);
                    Ok(Some(first))
                } else {
                    Ok(None)
                }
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
                if distrib_code != 3 {
                    return Ok(None);
                }
                let mut body = Vec::with_capacity(distrib_payload.len() + 1);
                body.push(distrib_code);
                body.extend_from_slice(&distrib_payload);
                let message = DistributedMessage::decode(&body)?;
                self.handle_distributed("server".to_owned(), message).await
            }
            ServerResponse::PossibleParents(candidates) => {
                self.handle_possible_parents(candidates).await?;
                Ok(None)
            }
            ServerResponse::CantConnectToPeer { token, username } => {
                self.pending_indirect.remove(&token);
                Ok(Some(SessionEvent::PeerConnectFailed { username }))
            }
            ServerResponse::CheckPrivileges { .. } => Ok(None),
            ServerResponse::Login(_) => Err(CoreError::UnexpectedServerMessage("login")),
        }
    }

    pub(super) async fn handle_connect_to_peer(
        &mut self,
        conn: ConnectToPeerResponse,
    ) -> Result<Option<SessionEvent>, CoreError> {
        if conn.connection_type == ConnectionType::File {
            return Ok(None);
        }
        let Ok(port) = u16::try_from(conn.port) else {
            return Ok(None);
        };
        let socket = SocketAddr::new(IpAddr::V4(conn.ip), port);
        match dial_pierce(socket, conn.token, self.config.connect_timeout).await {
            Ok(stream) => {
                self.register_peer(conn.username.clone(), conn.connection_type, stream);
                self.flush_pending_messages(&conn.username, conn.connection_type)
                    .await?;
                Ok(Some(SessionEvent::PeerConnected {
                    username: conn.username,
                    connection_type: conn.connection_type,
                }))
            }
            Err(_) => Ok(None),
        }
    }

    pub(super) async fn handle_possible_parents(
        &mut self,
        candidates: Vec<ParentCandidate>,
    ) -> Result<(), CoreError> {
        for candidate in candidates {
            let Ok(port) = u16::try_from(candidate.port) else {
                continue;
            };
            let addr = SocketAddr::new(IpAddr::V4(candidate.ip), port);
            self.parents
                .entry(candidate.username.clone())
                .or_insert(ParentInfo {
                    addr,
                    level: None,
                    root: None,
                });
        }
        if self.parent.is_some() {
            return Ok(());
        }
        let Some(candidate) = self
            .parents
            .iter()
            .find(|(name, info)| {
                info.level.is_none()
                    && *name != &self.config.username
                    && !self
                        .peers
                        .contains_key(&((*name).clone(), ConnectionType::Distributed))
            })
            .map(|(name, info)| (name.clone(), info.addr))
        else {
            return Ok(());
        };
        if let Ok(stream) = dial_direct(
            candidate.1,
            &self.config.username,
            ConnectionType::Distributed,
            self.config.connect_timeout,
        )
        .await
        {
            self.register_peer(candidate.0, ConnectionType::Distributed, stream);
        }
        Ok(())
    }
}
