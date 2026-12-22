use super::reader::read_peer_loop;
use super::*;
use crateseek_protocol::{
    ConnectionType, PeerMessage, ProtocolError, ServerRequest, write_peer_message,
};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::timeout;

impl Session {
    pub(super) async fn send_or_queue_peer(
        &mut self,
        username: &str,
        connection_type: ConnectionType,
        message: PeerMessage,
    ) -> Result<(), CoreError> {
        let key = (username.to_owned(), connection_type);
        if let Some(handle) = self.peers.get(&key) {
            let writer = handle.writer.clone();
            let duration = self.config.io_timeout;
            let result = timeout(duration, async {
                let mut guard = writer.lock().await;
                write_peer_message(&mut *guard, &message).await
            })
            .await
            .map_err(|_| CoreError::Timeout("peer write"))?;
            match result {
                Ok(()) => return Ok(()),
                Err(ProtocolError::Io(_)) => {}
                Err(err) => return Err(err.into()),
            }
        }
        if let Some(pending) = self.pending_address.get_mut(username) {
            pending.queued.push(message);
            return Ok(());
        }
        if self.pending_dials.contains(&key) {
            self.pending_address.insert(
                username.to_owned(),
                PendingAddress {
                    conn_type: connection_type,
                    queued: vec![message],
                },
            );
            return Ok(());
        }
        self.pending_address.insert(
            username.to_owned(),
            PendingAddress {
                conn_type: connection_type,
                queued: vec![message],
            },
        );
        self.send_server(ServerRequest::GetPeerAddress(username.to_owned()))
            .await?;
        Ok(())
    }

    pub(super) fn take_pending_address_queued(
        &mut self,
        username: &str,
        connection_type: ConnectionType,
    ) -> Vec<PeerMessage> {
        if self
            .pending_address
            .get(username)
            .is_some_and(|pending| pending.conn_type == connection_type)
        {
            self.pending_address
                .remove(username)
                .map(|pending| pending.queued)
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    pub(super) async fn flush_pending_messages(
        &mut self,
        username: &str,
        connection_type: ConnectionType,
    ) -> Result<(), CoreError> {
        if self
            .pending_address
            .get(username)
            .is_some_and(|pending| pending.conn_type == connection_type)
            && let Some(pending) = self.pending_address.remove(username)
        {
            self.flush_queued((username.to_owned(), connection_type), pending.queued)
                .await?;
        }
        let token = self
            .pending_indirect
            .iter()
            .find(|(_, pending)| {
                pending.username == username && pending.conn_type == connection_type
            })
            .map(|(token, _)| *token);
        if let Some(token) = token
            && let Some(pending) = self.pending_indirect.remove(&token)
        {
            self.flush_queued((username.to_owned(), connection_type), pending.queued)
                .await?;
        }
        Ok(())
    }

    pub(super) async fn flush_queued(
        &self,
        key: PeerKey,
        queued: Vec<PeerMessage>,
    ) -> Result<(), CoreError> {
        let Some(handle) = self.peers.get(&key) else {
            return Ok(());
        };
        let writer = handle.writer.clone();
        let duration = self.config.io_timeout;
        for message in queued {
            let result = timeout(duration, async {
                let mut guard = writer.lock().await;
                write_peer_message(&mut *guard, &message).await
            })
            .await
            .map_err(|_| CoreError::Timeout("peer write"))?;
            if let Err(ProtocolError::Io(_)) = result {
                break;
            }
        }
        Ok(())
    }

    pub(super) fn register_peer(
        &mut self,
        username: String,
        conn_type: ConnectionType,
        stream: TcpStream,
    ) {
        let key = (username.clone(), conn_type);
        let conn_id = self.next_conn_id;
        self.next_conn_id += 1;
        let (read_half, write_half) = stream.into_split();
        let writer = Arc::new(Mutex::new(write_half));
        let peer_tx = self.peer_tx.clone();
        let idle = self.config.peer_idle_timeout;
        let task = tokio::spawn(async move {
            read_peer_loop(read_half, conn_id, username, conn_type, peer_tx, idle).await;
        });
        let handle = PeerHandle {
            conn_id,
            writer,
            task,
        };
        if let Some(old) = self.peers.insert(key, handle) {
            old.task.abort();
        }
    }

    pub(super) async fn handle_peer_event(
        &mut self,
        event: PeerEvent,
    ) -> Result<Option<SessionEvent>, CoreError> {
        match event {
            PeerEvent::Closed { conn_id, key } => {
                if self
                    .peers
                    .get(&key)
                    .is_some_and(|handle| handle.conn_id == conn_id)
                {
                    if let Some(handle) = self.peers.remove(&key) {
                        handle.task.abort();
                    }
                    return Ok(Some(SessionEvent::PeerDisconnected {
                        username: key.0,
                        connection_type: key.1,
                    }));
                }
                Ok(None)
            }
            PeerEvent::Message {
                conn_id,
                username,
                conn_type,
                message,
            } => {
                if !self
                    .peers
                    .get(&(username.clone(), conn_type))
                    .is_some_and(|handle| handle.conn_id == conn_id)
                {
                    return Ok(None);
                }
                if let PeerMessage::FileSearchResponse(response) = message {
                    return Ok(Some(SessionEvent::SearchResult {
                        from: username,
                        response,
                    }));
                }
                Ok(Some(SessionEvent::PeerMessage {
                    from: username,
                    message,
                }))
            }
            PeerEvent::Distributed {
                conn_id,
                username,
                message,
            } => {
                if !self
                    .peers
                    .get(&(username.clone(), ConnectionType::Distributed))
                    .is_some_and(|handle| handle.conn_id == conn_id)
                {
                    return Ok(None);
                }
                self.handle_distributed(username, message).await
            }
        }
    }
}
