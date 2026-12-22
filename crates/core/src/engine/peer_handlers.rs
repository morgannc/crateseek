use super::*;
use crate::shares::{build_share_folders, find_shared_file, folder_contents};
use crateseek_protocol::{
    FolderContentsResponse, PeerMessage, SharedFileListResponse,
    TransferDirection as ProtoDirection,
};

impl Engine {
    pub(super) async fn handle_peer_message(
        &mut self,
        from: String,
        message: PeerMessage,
    ) -> Result<Option<EngineEvent>, CoreError> {
        match message {
            PeerMessage::GetShareFileList => {
                let rows = self.db.list_shared_files().await?;
                let response = PeerMessage::SharedFileListResponse(SharedFileListResponse {
                    public_folders: build_share_folders(&rows),
                    private_folders: Vec::new(),
                    unknown: 0,
                });
                self.send_peer(&from, response).await?;
                Ok(None)
            }
            PeerMessage::FolderContentsRequest { token, folder } => {
                let rows = self.db.list_shared_files().await?;
                let folders = folder_contents(&rows, &folder);
                let response = PeerMessage::FolderContentsResponse(FolderContentsResponse {
                    token,
                    folder_path: folder,
                    folders,
                });
                self.send_peer(&from, response).await?;
                Ok(None)
            }
            PeerMessage::QueueUpload { path } => {
                self.handle_queue_upload(&from, &path).await?;
                Ok(None)
            }
            PeerMessage::TransferRequest {
                direction,
                token,
                path,
                file_size,
            } => {
                match direction {
                    ProtoDirection::Upload => {
                        self.handle_incoming_transfer_request(&from, token, &path, file_size)
                            .await?;
                    }
                    ProtoDirection::Download => {
                        if find_shared_file(&self.db.list_shared_files().await?, &path).is_none() {
                            self.send_peer(
                                &from,
                                PeerMessage::UploadDenied {
                                    path,
                                    reason: "File is not shared.".to_owned(),
                                },
                            )
                            .await?;
                        } else {
                            self.send_peer(
                                &from,
                                PeerMessage::TransferResponse {
                                    token,
                                    allowed: false,
                                    reason: Some("Queued".to_owned()),
                                    file_size: None,
                                },
                            )
                            .await?;
                            self.handle_queue_upload(&from, &path).await?;
                        }
                    }
                }
                Ok(None)
            }
            PeerMessage::TransferResponse {
                token,
                allowed,
                reason,
                ..
            } => {
                self.handle_upload_response(&from, token, allowed, reason)
                    .await?;
                Ok(None)
            }
            PeerMessage::UploadDenied { path, reason } => {
                self.fail_download_by_path(&from, &path, reason).await?;
                Ok(None)
            }
            PeerMessage::UploadFailed { path } => {
                self.fail_download_by_path(&from, &path, "Upload failed".to_owned())
                    .await?;
                Ok(None)
            }
            PeerMessage::PlaceInQueueRequest { path } => {
                if find_shared_file(&self.db.list_shared_files().await?, &path).is_some() {
                    self.send_peer(&from, PeerMessage::PlaceInQueueResponse { path, place: 1 })
                        .await?;
                }
                Ok(None)
            }
            PeerMessage::SharedFileListResponse(response) => Ok(Some(EngineEvent::BrowseShares {
                username: from,
                folders: response.public_folders,
            })),
            PeerMessage::FolderContentsResponse(response) => {
                Ok(Some(EngineEvent::FolderContents {
                    username: from,
                    folder: response.folder_path,
                    folders: response.folders,
                }))
            }
            _ => Ok(None),
        }
    }

    pub(super) async fn handle_queue_upload(
        &mut self,
        username: &str,
        path: &str,
    ) -> Result<(), CoreError> {
        if self
            .settings
            .blocked_users
            .iter()
            .any(|blocked| blocked.eq_ignore_ascii_case(username))
        {
            self.send_peer(
                username,
                PeerMessage::UploadDenied {
                    path: path.to_owned(),
                    reason: "User is banned.".to_owned(),
                },
            )
            .await?;
            return Ok(());
        }
        let rows = self.db.list_shared_files().await?;
        let Some(file) = find_shared_file(&rows, path) else {
            self.send_peer(
                username,
                PeerMessage::UploadDenied {
                    path: path.to_owned(),
                    reason: "File is not shared.".to_owned(),
                },
            )
            .await?;
            return Ok(());
        };
        let size = u64::try_from(file.size).unwrap_or(0);
        let record = self
            .transfers
            .enqueue_upload(username, path, &file.local_path, size)
            .await?;
        self.transfers
            .update_state(record.id, &TransferState::Queued, Some(record.offset), None)
            .await?;
        self.start_queued_uploads().await?;
        let existing = self.transfers.list().await?;
        if existing.iter().any(|record| {
            record.username == username
                && record.remote_path == path
                && record.direction == LocalDirection::Upload
                && record.state == TransferState::Queued
        }) {
            self.send_peer(
                username,
                PeerMessage::PlaceInQueueResponse {
                    path: path.to_owned(),
                    place: 1,
                },
            )
            .await?;
        }
        Ok(())
    }

    pub(super) async fn handle_incoming_transfer_request(
        &mut self,
        username: &str,
        token: u32,
        path: &str,
        file_size: Option<u64>,
    ) -> Result<(), CoreError> {
        let rows = self.transfers.list().await?;
        let found = rows.into_iter().rev().find(|record| {
            record.direction == LocalDirection::Download
                && record.username == username
                && record.remote_path == path
                && !matches!(record.state, TransferState::Completed)
        });
        let Some(record) = found else {
            self.send_peer(
                username,
                PeerMessage::TransferResponse {
                    token,
                    allowed: false,
                    reason: Some("Not queued".to_owned()),
                    file_size: None,
                },
            )
            .await?;
            return Ok(());
        };
        match record.state {
            TransferState::Paused => {
                self.send_peer(
                    username,
                    PeerMessage::TransferResponse {
                        token,
                        allowed: false,
                        reason: Some("Paused".to_owned()),
                        file_size: None,
                    },
                )
                .await?;
                return Ok(());
            }
            TransferState::Completed => {
                self.send_peer(
                    username,
                    PeerMessage::TransferResponse {
                        token,
                        allowed: false,
                        reason: Some("Complete".to_owned()),
                        file_size: None,
                    },
                )
                .await?;
                return Ok(());
            }
            _ => {}
        }
        let size = file_size.unwrap_or(record.size);
        self.transfers
            .update_state(
                record.id,
                &TransferState::Connecting,
                Some(record.offset),
                Some(token),
            )
            .await?;
        self.download_tokens.insert(token, record.id);
        self.send_peer(
            username,
            PeerMessage::TransferResponse {
                token,
                allowed: true,
                reason: None,
                file_size: Some(size),
            },
        )
        .await?;
        Ok(())
    }

    pub(super) async fn handle_upload_response(
        &mut self,
        username: &str,
        token: u32,
        allowed: bool,
        reason: Option<String>,
    ) -> Result<(), CoreError> {
        let Some(id) = self.upload_tokens.get(&token).copied() else {
            return Ok(());
        };
        if !allowed {
            self.upload_tokens.remove(&token);
            self.transfers
                .update_state(
                    id,
                    &TransferState::Failed {
                        reason: reason.unwrap_or_else(|| "Denied".to_owned()),
                    },
                    None,
                    None,
                )
                .await?;
            self.start_queued_uploads().await?;
            return Ok(());
        }
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        if let Err(err) = session.open_file_connection(username, token).await {
            self.upload_tokens.remove(&token);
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
            self.start_queued_uploads().await?;
        }
        Ok(())
    }

    pub(super) async fn fail_download_by_path(
        &mut self,
        username: &str,
        path: &str,
        reason: String,
    ) -> Result<(), CoreError> {
        let rows = self.transfers.list().await?;
        if let Some(record) = rows.into_iter().find(|record| {
            record.direction == LocalDirection::Download
                && record.username == username
                && record.remote_path == path
                && matches!(
                    record.state,
                    TransferState::Queued | TransferState::Connecting | TransferState::Transferring
                )
        }) {
            self.download_tokens.retain(|_, value| *value != record.id);
            self.transfers
                .update_state(
                    record.id,
                    &TransferState::Failed { reason },
                    Some(record.offset),
                    None,
                )
                .await?;
        }
        Ok(())
    }
}
