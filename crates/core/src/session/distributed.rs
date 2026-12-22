use super::*;
use crateseek_protocol::{
    DistributedMessage, PeerMessage, ProtocolError, ServerRequest, write_distributed_message,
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
                if level >= 0
                    && let Some(info) = self.parents.get_mut(&from)
                {
                    info.level = Some(level);
                    if level == 0 {
                        info.root = Some(from.clone());
                    }
                }
                Ok(None)
            }
            DistributedMessage::BranchRoot(root) => {
                if let Some(info) = self.parents.get_mut(&from) {
                    info.root = Some(root);
                }
                Ok(None)
            }
            DistributedMessage::Search(search) => {
                if self.parent.is_none() && from != "server" {
                    self.adopt_parent(&from).await?;
                }
                self.forward_distributed(&from, DistributedMessage::Search(search.clone()))
                    .await?;
                if let Some(response) =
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
                    from: search.username.clone(),
                    token: search.token,
                    query: search.query,
                }))
            }
            DistributedMessage::EmbeddedMessage { .. }
            | DistributedMessage::Ping
            | DistributedMessage::ChildDepth(_) => Ok(None),
        }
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
        parent: &str,
        message: DistributedMessage,
    ) -> Result<(), CoreError> {
        let keys: Vec<PeerKey> = self
            .peers
            .keys()
            .filter(|(name, kind)| *kind == ConnectionType::Distributed && name != parent)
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
