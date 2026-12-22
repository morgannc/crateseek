use super::*;
use crateseek_protocol::{PeerMessage, TransferDirection as ProtoDirection};

impl Engine {
    pub fn listen_port(&self) -> Option<u16> {
        self.session.as_ref().map(Session::listen_port)
    }

    pub(super) async fn transfers_event(&self) -> Result<Option<EngineEvent>, CoreError> {
        Ok(Some(EngineEvent::Transfers(self.transfers.list().await?)))
    }

    pub(super) fn allocate_token(&mut self) -> u32 {
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1).max(1);
        token
    }

    pub(super) async fn send_peer(
        &mut self,
        username: &str,
        message: PeerMessage,
    ) -> Result<(), CoreError> {
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        session
            .send_peer_message(username, ConnectionType::Peer, message)
            .await
    }

    pub(super) async fn start_queued_uploads(&mut self) -> Result<(), CoreError> {
        if self.session.is_none() {
            return Ok(());
        }
        loop {
            let active = self.transfers.active_upload_count().await?;
            if active >= self.settings.upload_slots {
                break;
            }
            let rows = self.transfers.list().await?;
            let Some(record) = rows.into_iter().find(|record| {
                record.direction == LocalDirection::Upload && record.state == TransferState::Queued
            }) else {
                break;
            };
            let token = self.allocate_token();
            self.transfers
                .update_state(
                    record.id,
                    &TransferState::Connecting,
                    Some(record.offset),
                    Some(token),
                )
                .await?;
            self.upload_tokens.insert(token, record.id);
            let message = PeerMessage::TransferRequest {
                direction: ProtoDirection::Upload,
                token,
                path: record.remote_path.clone(),
                file_size: Some(record.size),
            };
            if let Err(err) = self.send_peer(&record.username, message).await {
                self.upload_tokens.remove(&token);
                self.transfers
                    .update_state(
                        record.id,
                        &TransferState::Failed {
                            reason: err.to_string(),
                        },
                        Some(record.offset),
                        None,
                    )
                    .await?;
                break;
            }
        }
        Ok(())
    }
}
