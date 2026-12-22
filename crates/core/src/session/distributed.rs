use super::*;
use crateseek_protocol::{
    DistributedMessage, DistributedSearch, PeerMessage, ProtocolError, ServerRequest,
    write_distributed_message,
};
use tokio::time::timeout;

impl Session {
    pub(super) async fn handle_distributed(
        &mut self,
        from: String,
        message: DistributedMessage,
    ) -> Result<Option<SessionEvent>, CoreError> {
        match message {
            DistributedMessage::BranchLevel(level) => {
                self.record_branch_level(&from, level);
                Ok(None)
            }
            DistributedMessage::BranchRoot(root) => {
                self.record_branch_root(&from, root);
                Ok(None)
            }
            DistributedMessage::Search(search) => {
                self.handle_distributed_search(from, search).await
            }
            DistributedMessage::EmbeddedMessage {
                distrib_code,
                distrib_payload,
            } => {
                self.handle_embedded_message(from, distrib_code, distrib_payload)
                    .await
            }
            DistributedMessage::Ping | DistributedMessage::ChildDepth(_) => Ok(None),
        }
    }

    pub(super) async fn handle_server_embedded(
        &mut self,
        distrib_code: u8,
        distrib_payload: Vec<u8>,
    ) -> Result<Option<SessionEvent>, CoreError> {
        if distrib_code != 3 {
            return Ok(None);
        }
        self.handle_embedded_message("server".to_owned(), distrib_code, distrib_payload)
            .await
    }

    async fn handle_embedded_message(
        &mut self,
        from: String,
        distrib_code: u8,
        distrib_payload: Vec<u8>,
    ) -> Result<Option<SessionEvent>, CoreError> {
        let mut body = Vec::with_capacity(distrib_payload.len() + 1);
        body.push(distrib_code);
        body.extend_from_slice(&distrib_payload);
        let inner = match DistributedMessage::decode(&body) {
            Ok(inner) => inner,
            Err(err) => {
                tracing::debug!(%err, "ignoring malformed embedded distributed message");
                return Ok(None);
            }
        };
        match inner {
            DistributedMessage::Search(search) => {
                self.handle_distributed_search(from, search).await
            }
            DistributedMessage::BranchLevel(level) => {
                self.record_branch_level(&from, level);
                Ok(None)
            }
            DistributedMessage::BranchRoot(root) => {
                self.record_branch_root(&from, root);
                Ok(None)
            }
            DistributedMessage::EmbeddedMessage { .. }
            | DistributedMessage::Ping
            | DistributedMessage::ChildDepth(_) => Ok(None),
        }
    }

    async fn handle_distributed_search(
        &mut self,
        from: String,
        search: DistributedSearch,
    ) -> Result<Option<SessionEvent>, CoreError> {
        if self.parent.is_none() && from != "server" {
            self.adopt_parent(&from).await?;
        }
        self.forward_distributed(&from, DistributedMessage::Search(search.clone()))
            .await?;
        if search.username != self.config.username
            && let Some(response) =
                self.shares
                    .search_response(&self.config.username, search.token, &search.query)
        {
            self.send_or_queue_peer(
                &search.username,
                ConnectionType::Peer,
                PeerMessage::FileSearchResponse(response),
            )
            .await?;
        }
        Ok(Some(SessionEvent::DistributedSearch {
            from: search.username,
            token: search.token,
            query: search.query,
        }))
    }

    fn record_branch_level(&mut self, from: &str, level: i32) {
        if level < 0 || !self.branch_sender_known(from) {
            return;
        }
        let info = self.parents.entry(from.to_owned()).or_insert(ParentInfo {
            addr: None,
            level: None,
            root: None,
        });
        info.level = Some(level);
        if level == 0 {
            info.root = Some(from.to_owned());
        }
    }

    fn record_branch_root(&mut self, from: &str, root: String) {
        if !self.branch_sender_known(from) {
            return;
        }
        let info = self.parents.entry(from.to_owned()).or_insert(ParentInfo {
            addr: None,
            level: None,
            root: None,
        });
        info.root = Some(root);
    }

    fn branch_sender_known(&self, from: &str) -> bool {
        self.parents.contains_key(from)
            || self
                .peers
                .contains_key(&(from.to_owned(), ConnectionType::Distributed))
    }

    pub(super) async fn adopt_parent(&mut self, username: &str) -> Result<(), CoreError> {
        let Some(info) = self.parents.get(username) else {
            return Ok(());
        };
        let Some(level) = info.level else {
            return Ok(());
        };
        let root = info.root.clone().unwrap_or_else(|| username.to_owned());
        let new_level = level + 1;
        self.parent = Some(username.to_owned());
        self.branch_level = new_level;
        self.branch_root = root.clone();
        self.send_server(ServerRequest::HaveNoParent(false)).await?;
        self.send_server(ServerRequest::BranchRoot(root.clone()))
            .await?;
        self.send_server(ServerRequest::BranchLevel(new_level))
            .await?;
        self.send_server(ServerRequest::AcceptChildren(true))
            .await?;
        self.broadcast_distributed(DistributedMessage::BranchLevel(new_level), Some(username))
            .await?;
        self.broadcast_distributed(DistributedMessage::BranchRoot(root), Some(username))
            .await?;
        Ok(())
    }

    pub(super) async fn forward_distributed(
        &mut self,
        source: &str,
        message: DistributedMessage,
    ) -> Result<(), CoreError> {
        let parent = self.parent.clone();
        let keys: Vec<PeerKey> = self
            .peers
            .keys()
            .filter(|(name, kind)| {
                *kind == ConnectionType::Distributed
                    && name != source
                    && Some(name.as_str()) != parent.as_deref()
            })
            .cloned()
            .collect();
        for key in keys {
            self.send_distributed_to(&key, message.clone()).await?;
        }
        Ok(())
    }

    pub(super) async fn broadcast_distributed(
        &mut self,
        message: DistributedMessage,
        exclude: Option<&str>,
    ) -> Result<(), CoreError> {
        let keys: Vec<PeerKey> = self
            .peers
            .keys()
            .filter(|(name, kind)| {
                *kind == ConnectionType::Distributed && Some(name.as_str()) != exclude
            })
            .cloned()
            .collect();
        for key in keys {
            self.send_distributed_to(&key, message.clone()).await?;
        }
        Ok(())
    }

    pub(super) async fn send_distributed_to(
        &self,
        key: &PeerKey,
        message: DistributedMessage,
    ) -> Result<(), CoreError> {
        let Some(handle) = self.peers.get(key) else {
            return Ok(());
        };
        let writer = handle.writer.clone();
        let duration = self.config.io_timeout;
        let result = timeout(duration, async {
            let mut guard = writer.lock().await;
            write_distributed_message(&mut *guard, &message).await
        })
        .await
        .map_err(|_| CoreError::Timeout("distributed write"))?;
        if let Err(err) = result
            && !matches!(err, ProtocolError::Io(_))
        {
            return Err(err.into());
        }
        Ok(())
    }
}
