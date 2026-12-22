use super::*;

impl Engine {
    pub async fn list_transfers(&self) -> Result<Vec<TransferRecord>, CoreError> {
        self.transfers.list().await
    }

    pub async fn enqueue_download(
        &mut self,
        username: &str,
        remote_path: &str,
        size: u64,
    ) -> Result<TransferRecord, CoreError> {
        let record = self
            .transfers
            .enqueue_download(username, remote_path, size, &self.settings.download_dir)
            .await?;
        self.request_download(&record).await?;
        self.transfers
            .get(record.id)
            .await?
            .ok_or_else(|| CoreError::NotFound("transfer".to_owned()))
    }

    pub async fn download_folder(
        &mut self,
        username: &str,
        files: &[SharedFile],
    ) -> Result<Vec<TransferRecord>, CoreError> {
        let records = self
            .transfers
            .enqueue_folder(username, files, &self.settings.download_dir)
            .await?;
        for record in &records {
            self.request_download(record).await?;
        }
        Ok(records)
    }

    async fn request_download(&mut self, record: &TransferRecord) -> Result<(), CoreError> {
        if self.session.is_none() {
            return Ok(());
        }
        self.send_peer(
            &record.username,
            PeerMessage::QueueUpload {
                path: record.remote_path.clone(),
            },
        )
        .await?;
        self.transfers
            .update_state(
                record.id,
                &TransferState::Connecting,
                Some(record.offset),
                None,
            )
            .await?;
        Ok(())
    }

    pub async fn retry_transfer(&mut self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        let Some(record) = self.transfers.resume(id).await? else {
            return Ok(None);
        };
        if record.direction == LocalDirection::Download && record.state == TransferState::Queued {
            self.request_download(&record).await?;
        } else if record.direction == LocalDirection::Upload {
            self.start_queued_uploads().await?;
        }
        self.transfers.get(id).await
    }

    pub async fn pause_transfer(&mut self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        if let Some(flag) = self
            .active_downloads
            .get(&id)
            .or_else(|| self.active_uploads.get(&id))
        {
            flag.store(true, Ordering::Relaxed);
        }
        self.transfers.pause(id).await
    }

    pub async fn cancel_transfer(&mut self, id: i64) -> Result<Option<TransferRecord>, CoreError> {
        if let Some(flag) = self.active_downloads.get(&id).cloned() {
            flag.store(true, Ordering::Relaxed);
        }
        if let Some(flag) = self.active_uploads.get(&id).cloned() {
            flag.store(true, Ordering::Relaxed);
        }
        self.download_tokens.retain(|_, value| *value != id);
        self.upload_tokens.retain(|_, value| *value != id);
        self.active_downloads.remove(&id);
        self.active_uploads.remove(&id);
        let record = self.transfers.cancel(id).await?;
        self.start_queued_uploads().await?;
        Ok(record)
    }
}
