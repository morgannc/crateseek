use crateseek_core::{TransferDirection, TransferRecord, TransferState};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct TransferDto {
    #[ts(type = "number")]
    pub id: i64,
    pub direction: String,
    pub username: String,
    pub remote_path: String,
    pub local_path: String,
    #[ts(type = "number")]
    pub size: u64,
    #[ts(type = "number")]
    pub offset: u64,
    pub state: String,
    pub error: Option<String>,
    pub token: Option<u32>,
}

impl From<TransferRecord> for TransferDto {
    fn from(value: TransferRecord) -> Self {
        let (state, error) = match value.state {
            TransferState::Queued => ("queued".to_owned(), None),
            TransferState::Connecting => ("connecting".to_owned(), None),
            TransferState::Transferring => ("transferring".to_owned(), None),
            TransferState::Paused => ("paused".to_owned(), None),
            TransferState::Completed => ("completed".to_owned(), None),
            TransferState::Failed { reason } => ("failed".to_owned(), Some(reason)),
        };
        let direction = match value.direction {
            TransferDirection::Download => "download",
            TransferDirection::Upload => "upload",
        };
        Self {
            id: value.id,
            direction: direction.to_owned(),
            username: value.username,
            remote_path: value.remote_path,
            local_path: value.local_path,
            size: value.size,
            offset: value.offset,
            state,
            error,
            token: value.token,
        }
    }
}
