use super::*;
use crate::transfer_io::{DownloadOutcome, UploadOutcome, receive_download, send_upload};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

impl Engine {
    pub(super) async fn handle_session_event(
        &mut self,
        event: SessionEvent,
    ) -> Result<Option<EngineEvent>, CoreError> {
        match event {
            SessionEvent::SearchResult { from, response } => {
                let delta = self
                    .search
                    .add_response(response.token, &from, &response)
                    .await?;
                Ok(delta.map(EngineEvent::SearchDelta))
            }
            SessionEvent::PeerMessage { from, message } => {
                self.handle_peer_message(from, message).await
            }
            SessionEvent::FileConnection {
                username,
                token,
                outgoing,
                stream,
            } => {
                if outgoing {
                    self.start_upload_stream(username, token, stream);
                } else {
                    self.start_download_stream(username, token, stream);
                }
                Ok(self.transfers_event().await?)
            }
            SessionEvent::FileConnectionFailed {
                username,
                token,
                reason,
            } => {
                if let Some(id) = self.upload_tokens.remove(&token) {
                    self.transfers
                        .update_state(id, &TransferState::Failed { reason }, None, None)
                        .await?;
                    self.start_queued_uploads().await?;
                } else {
                    let _ = username;
                }
                Ok(self.transfers_event().await?)
            }
            SessionEvent::PeerConnected { .. }
            | SessionEvent::PeerDisconnected { .. }
            | SessionEvent::PeerConnectFailed { .. }
            | SessionEvent::DistributedSearch { .. }
            | SessionEvent::Ready { .. } => Ok(None),
        }
    }

    pub(super) fn start_download_stream(
        &mut self,
        _username: String,
        token: u32,
        stream: tokio::net::TcpStream,
    ) {
        let Some(id) = self.download_tokens.remove(&token) else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_downloads.insert(id, cancel.clone());
        let manager = self.transfers.clone();
        let tx = self.transfer_tx.clone();
        let progress = self.progress_tx.clone();
        tokio::spawn(async move {
            let outcome = match manager.get(id).await {
                Ok(Some(record)) => {
                    let _ = manager
                        .update_state(id, &TransferState::Transferring, Some(record.offset), None)
                        .await;
                    receive_download(stream, &record, cancel, &manager, Some(progress)).await
                }
                Ok(None) => Err(CoreError::NotFound("transfer".to_owned())),
                Err(err) => Err(err),
            };
            let _ = tx
                .send(TransferTaskEvent::DownloadFinished { id, token, outcome })
                .await;
        });
    }

    pub(super) fn start_upload_stream(
        &mut self,
        _username: String,
        token: u32,
        stream: tokio::net::TcpStream,
    ) {
        let Some(id) = self.upload_tokens.get(&token).copied() else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.active_uploads.insert(id, cancel.clone());
        let manager = self.transfers.clone();
        let tx = self.transfer_tx.clone();
        let progress = self.progress_tx.clone();
        let speed_limit = self.settings.upload_speed_limit_kbps;
        tokio::spawn(async move {
            let outcome = match manager.get(id).await {
                Ok(Some(record)) => {
                    let _ = manager
                        .update_state(id, &TransferState::Transferring, Some(record.offset), None)
                        .await;
                    send_upload(
                        stream,
                        &record.local_path,
                        record.size,
                        speed_limit,
                        cancel,
                        &manager,
                        id,
                        Some(progress),
                    )
                    .await
                }
                Ok(None) => Err(CoreError::NotFound("transfer".to_owned())),
                Err(err) => Err(err),
            };
            let _ = tx
                .send(TransferTaskEvent::UploadFinished { id, token, outcome })
                .await;
        });
    }

    pub(super) async fn handle_transfer_event(
        &mut self,
        event: TransferTaskEvent,
    ) -> Result<Option<EngineEvent>, CoreError> {
        match event {
            TransferTaskEvent::DownloadFinished { id, token, outcome } => {
                self.active_downloads.remove(&id);
                self.download_tokens
                    .retain(|key, value| *key != token || *value != id);
                match outcome {
                    Ok(DownloadOutcome::Completed { .. }) => {
                        if let Some(record) = self.transfers.get(id).await?
                            && let Err(error) = self
                                .wishlist
                                .mark_owned_for_download(Path::new(&record.local_path))
                                .await
                        {
                            tracing::warn!(%error, "wishlist update after download failed");
                        }
                    }
                    Ok(DownloadOutcome::Paused { offset })
                    | Ok(DownloadOutcome::Cancelled { offset }) => {
                        let _ = token;
                        if let Some(record) = self.transfers.get(id).await?
                            && !matches!(
                                record.state,
                                TransferState::Completed | TransferState::Failed { .. }
                            )
                        {
                            self.transfers
                                .update_state(id, &TransferState::Paused, Some(offset), None)
                                .await?;
                        }
                    }
                    Ok(DownloadOutcome::Interrupted { offset }) => {
                        if let Some(record) = self.transfers.get(id).await? {
                            self.transfers
                                .update_state(
                                    id,
                                    &TransferState::Failed {
                                        reason: "connection interrupted".to_owned(),
                                    },
                                    Some(offset),
                                    None,
                                )
                                .await?;
                            let _ = record;
                        }
                    }
                    Err(err) => {
                        if self.transfers.get(id).await?.is_some() {
                            let offset = self
                                .transfers
                                .get(id)
                                .await?
                                .map(|record| record.offset)
                                .unwrap_or(0);
                            self.transfers
                                .update_state(
                                    id,
                                    &TransferState::Failed {
                                        reason: err.to_string(),
                                    },
                                    Some(offset),
                                    None,
                                )
                                .await?;
                        }
                    }
                }
                Ok(self.transfers_event().await?)
            }
            TransferTaskEvent::UploadFinished { id, token, outcome } => {
                self.active_uploads.remove(&id);
                self.upload_tokens
                    .retain(|key, value| *key != token || *value != id);
                match outcome {
                    Ok(UploadOutcome::Completed { bytes_sent }) => {
                        if self.transfers.get(id).await?.is_some() {
                            self.transfers
                                .update_state(id, &TransferState::Completed, Some(bytes_sent), None)
                                .await?;
                        }
                    }
                    Ok(UploadOutcome::Cancelled { bytes_sent }) => {
                        if self.transfers.get(id).await?.is_some() {
                            self.transfers
                                .update_state(id, &TransferState::Paused, Some(bytes_sent), None)
                                .await?;
                        }
                    }
                    Err(err) => {
                        if self.transfers.get(id).await?.is_some() {
                            self.transfers
                                .update_state(
                                    id,
                                    &TransferState::Failed {
                                        reason: err.to_string(),
                                    },
                                    None,
                                    None,
                                )
                                .await?;
                        }
                    }
                }
                self.start_queued_uploads().await?;
                Ok(self.transfers_event().await?)
            }
        }
    }
}
