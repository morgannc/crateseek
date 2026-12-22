use crateseek_core::{EngineEvent, Settings};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod browse;
mod metadata;
mod phase4;
mod phase5;
mod search;
mod transfers;

pub use browse::*;
pub use metadata::*;
pub use phase4::*;
pub use phase5::*;
pub use search::*;
pub use transfers::*;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SettingsInput {
    pub username: String,
    pub listen_port: u16,
    pub download_dir: String,
    pub share_folders: Vec<String>,
    pub upload_slots: u32,
    pub upload_speed_limit_kbps: Option<u32>,
    pub max_search_results: usize,
    pub blocked_users: Vec<String>,
    pub feed_urls: Vec<String>,
    pub first_run_complete: bool,
    pub password: Option<String>,
}

impl SettingsInput {
    pub fn to_settings(&self) -> Settings {
        Settings {
            username: self.username.clone(),
            listen_port: self.listen_port,
            download_dir: self.download_dir.clone().into(),
            share_folders: self.share_folders.iter().map(Into::into).collect(),
            upload_slots: self.upload_slots,
            upload_speed_limit_kbps: self.upload_speed_limit_kbps,
            max_search_results: self.max_search_results,
            blocked_users: self.blocked_users.clone(),
            feed_urls: self.feed_urls.clone(),
            first_run_complete: self.first_run_complete,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SettingsView {
    pub username: String,
    pub listen_port: u16,
    pub download_dir: String,
    pub share_folders: Vec<String>,
    pub upload_slots: u32,
    pub upload_speed_limit_kbps: Option<u32>,
    pub max_search_results: usize,
    pub blocked_users: Vec<String>,
    pub feed_urls: Vec<String>,
    pub first_run_complete: bool,
    pub password_saved: bool,
    pub password_available: bool,
}

impl SettingsView {
    pub fn from_settings(
        settings: &Settings,
        password_saved: bool,
        password_available: bool,
    ) -> Self {
        Self {
            username: settings.username.clone(),
            listen_port: settings.listen_port,
            download_dir: settings.download_dir.to_string_lossy().to_string(),
            share_folders: settings
                .share_folders
                .iter()
                .map(|path| path.to_string_lossy().to_string())
                .collect(),
            upload_slots: settings.upload_slots,
            upload_speed_limit_kbps: settings.upload_speed_limit_kbps,
            max_search_results: settings.max_search_results,
            blocked_users: settings.blocked_users.clone(),
            feed_urls: settings.feed_urls.clone(),
            first_run_complete: settings.first_run_complete,
            password_saved,
            password_available,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct Bootstrap {
    pub settings: SettingsView,
    pub searches: Vec<SearchTabDto>,
    pub transfers: Vec<TransferDto>,
    pub shared_files: Vec<ShareFileDto>,
    pub genres: Vec<GenreDto>,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct BrowseSharesDto {
    pub username: String,
    pub folders: Vec<FolderDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FolderContentsDto {
    pub username: String,
    pub folder: String,
    pub folders: Vec<FolderDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct BackendEvent {
    pub kind: String,
    pub search_delta: Option<SearchDeltaDto>,
    pub transfers: Option<Vec<TransferDto>>,
    pub browse: Option<BrowseSharesDto>,
    pub folder_contents: Option<FolderContentsDto>,
    pub message: Option<String>,
    pub connected: Option<bool>,
    pub follows_new: Option<Vec<NewReleaseEventDto>>,
    pub analysis_updated: Option<Vec<SharedTrackAnalysisDto>>,
}

impl BackendEvent {
    fn new(kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            search_delta: None,
            transfers: None,
            browse: None,
            folder_contents: None,
            message: None,
            connected: None,
            follows_new: None,
            analysis_updated: None,
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        let mut event = Self::new("error");
        event.message = Some(message.into());
        event
    }

    pub fn connection(connected: bool) -> Self {
        let mut event = Self::new("connection");
        event.connected = Some(connected);
        event
    }

    pub fn transfers(transfers: Vec<TransferDto>) -> Self {
        let mut event = Self::new("transfers");
        event.transfers = Some(transfers);
        event
    }

    pub fn follows_new(events: Vec<NewReleaseEventDto>) -> Self {
        let mut event = Self::new("follows_new");
        event.follows_new = Some(events);
        event
    }

    pub fn analysis_updated(analysis: Vec<SharedTrackAnalysisDto>) -> Self {
        let mut event = Self::new("analysis_updated");
        event.analysis_updated = Some(analysis);
        event
    }

    pub fn from_engine(event: EngineEvent) -> Self {
        match event {
            EngineEvent::SearchDelta(delta) => {
                let mut out = Self::new("search_delta");
                out.search_delta = Some(delta.into());
                out
            }
            EngineEvent::Transfers(transfers) => {
                Self::transfers(transfers.into_iter().map(Into::into).collect())
            }
            EngineEvent::BrowseShares { username, folders } => {
                let mut out = Self::new("browse");
                out.browse = Some(BrowseSharesDto {
                    username,
                    folders: folders.into_iter().map(Into::into).collect(),
                });
                out
            }
            EngineEvent::FolderContents {
                username,
                folder,
                folders,
            } => {
                let mut out = Self::new("folder_contents");
                out.folder_contents = Some(FolderContentsDto {
                    username,
                    folder,
                    folders: folders.into_iter().map(Into::into).collect(),
                });
                out
            }
            EngineEvent::Error(message) => Self::error(message),
        }
    }
}
