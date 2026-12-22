use super::*;
use crate::shares::{ScanReport, scan_shares, share_index_from_rows};
use std::time::Duration;

pub(super) const SHARE_SCAN_INTERVAL: Duration = Duration::from_secs(300);

impl Engine {
    pub async fn scan_shares(&mut self) -> Result<ScanReport, CoreError> {
        let report = scan_shares(&self.db, &self.settings.share_folders).await?;
        let rows = self.db.list_shared_files().await?;
        let index = share_index_from_rows(&rows);
        if let Some(session) = self.session.as_mut() {
            session.set_shares(index);
        }
        self.last_scan = Some(tokio::time::Instant::now());
        Ok(report)
    }

    pub fn set_share_scan_interval(&mut self, interval: Duration) {
        self.scan_interval = interval;
    }

    pub(super) async fn maybe_background_scan(&mut self) -> Result<Option<ScanReport>, CoreError> {
        if self.settings.share_folders.is_empty() {
            return Ok(None);
        }
        let due = self
            .last_scan
            .is_none_or(|last| last.elapsed() >= self.scan_interval);
        if !due {
            return Ok(None);
        }
        self.last_scan = Some(tokio::time::Instant::now());
        let report = self.scan_shares().await?;
        Ok(Some(report))
    }
}
