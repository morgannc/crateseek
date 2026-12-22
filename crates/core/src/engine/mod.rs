use crate::analysis::AnalysisStore;
use crate::db::{Database, SharedFileRow};
use crate::error::CoreError;
use crate::follows::FollowManager;
use crate::playlists::PlaylistManager;
use crate::search::{SearchDelta, SearchFilters, SearchManager, SearchTab};
use crate::session::{ClientConfig, Session, SessionEvent};
use crate::settings::{PasswordStore, Settings, SettingsStore};
use crate::shares::share_index_from_rows;
use crate::transfer_io::{DownloadOutcome, UploadOutcome};
use crate::transfers::{
    TransferDirection as LocalDirection, TransferManager, TransferRecord, TransferState,
};
use crate::wishlist::WishlistManager;
use crateseek_protocol::{ConnectionType, PeerMessage, ShareFolder, SharedFile};
pub use resolver::{resolve_addr_str, resolve_server_addr};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

mod network;
mod peer_handlers;
mod phase4;
mod phase5;
mod resolver;
mod scan;
mod session_events;
mod transfers_ops;

pub const DEFAULT_SERVER_ADDR: &str = "server.slsknet.org:2242";

#[derive(Debug)]
pub enum EngineEvent {
    SearchDelta(SearchDelta),
    Transfers(Vec<TransferRecord>),
    BrowseShares {
        username: String,
        folders: Vec<ShareFolder>,
    },
    FolderContents {
        username: String,
        folder: String,
        folders: Vec<ShareFolder>,
    },
    Error(String),
}

enum TransferTaskEvent {
    DownloadFinished {
        id: i64,
        token: u32,
        outcome: Result<DownloadOutcome, CoreError>,
    },
    UploadFinished {
        id: i64,
        token: u32,
        outcome: Result<UploadOutcome, CoreError>,
    },
}

pub struct Engine {
    db: Database,
    settings_store: SettingsStore,
    settings: Settings,
    search: SearchManager,
    transfers: TransferManager,
    playlists: PlaylistManager,
    wishlist: WishlistManager,
    follows: FollowManager,
    analysis: AnalysisStore,
    session: Option<Session>,
    session_password: Option<String>,
    transfer_tx: mpsc::Sender<TransferTaskEvent>,
    transfer_rx: mpsc::Receiver<TransferTaskEvent>,
    progress_tx: mpsc::Sender<i64>,
    progress_rx: mpsc::Receiver<i64>,
    active_downloads: HashMap<i64, Arc<AtomicBool>>,
    active_uploads: HashMap<i64, Arc<AtomicBool>>,
    download_tokens: HashMap<u32, i64>,
    upload_tokens: HashMap<u32, i64>,
    next_token: u32,
    last_scan: Option<tokio::time::Instant>,
    scan_interval: Duration,
}

impl Engine {
    pub async fn new(db: Database, passwords: Arc<dyn PasswordStore>) -> Result<Self, CoreError> {
        let settings_store = SettingsStore::new(db.clone(), passwords);
        let settings = settings_store.load().await?;
        let mut search = SearchManager::new(db.clone(), settings.max_search_results);
        search.load_history().await?;
        let transfers = TransferManager::new(db.clone());
        let _ = transfers.recover().await?;
        let playlists = PlaylistManager::new(db.clone());
        let wishlist = WishlistManager::new(db.clone());
        let follows = FollowManager::new(db.clone());
        let analysis = AnalysisStore::new(db.clone());
        let (transfer_tx, transfer_rx) = mpsc::channel(128);
        let (progress_tx, progress_rx) = mpsc::channel(64);
        Ok(Self {
            db,
            settings_store,
            settings,
            search,
            transfers,
            playlists,
            wishlist,
            follows,
            analysis,
            session: None,
            session_password: None,
            transfer_tx,
            transfer_rx,
            progress_tx,
            progress_rx,
            active_downloads: HashMap::new(),
            active_uploads: HashMap::new(),
            download_tokens: HashMap::new(),
            upload_tokens: HashMap::new(),
            next_token: 1,
            last_scan: None,
            scan_interval: scan::SHARE_SCAN_INTERVAL,
        })
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn settings_store(&self) -> &SettingsStore {
        &self.settings_store
    }

    pub fn search(&self) -> &SearchManager {
        &self.search
    }

    pub fn transfers(&self) -> &TransferManager {
        &self.transfers
    }

    pub fn is_connected(&self) -> bool {
        self.session.is_some()
    }

    pub async fn update_settings(
        &mut self,
        mut settings: Settings,
        password: Option<String>,
    ) -> Result<bool, CoreError> {
        settings.normalize_paths();
        settings.validate()?;
        self.settings_store.save(&settings).await?;
        self.search.set_max_results(settings.max_search_results);
        if let Some(password) = password
            && !password.is_empty()
        {
            self.session_password = Some(password.clone());
            self.settings_store
                .save_password(&settings.username, &password);
        }
        if self.settings.share_folders != settings.share_folders {
            self.last_scan = None;
        }
        self.settings = settings;
        Ok(!self.settings.username.is_empty()
            && self
                .settings_store
                .get_password(&self.settings.username)
                .is_some())
    }

    pub fn set_session_password(&mut self, password: String) -> bool {
        let account = self.settings.username.clone();
        let saved = if account.is_empty() {
            false
        } else {
            self.settings_store.save_password(&account, &password)
        };
        self.session_password = Some(password);
        saved
    }

    pub fn password_saved(&self) -> bool {
        !self.settings.username.is_empty()
            && self
                .settings_store
                .get_password(&self.settings.username)
                .is_some()
    }

    pub async fn list_shared_files(&self) -> Result<Vec<SharedFileRow>, CoreError> {
        self.db.list_shared_files().await
    }

    pub fn password_available(&self) -> Option<String> {
        self.settings_store
            .get_password(&self.settings.username)
            .or_else(|| self.session_password.clone())
    }

    pub async fn connect_to(&mut self, server_addr: SocketAddr) -> Result<(), CoreError> {
        if self.session.is_some() {
            return Err(CoreError::InvalidInput("already connected".to_owned()));
        }
        if self.settings.username.is_empty() {
            return Err(CoreError::InvalidInput(
                "account username is not configured".to_owned(),
            ));
        }
        let Some(password) = self.password_available() else {
            return Err(CoreError::InvalidInput(
                "password is required (keyring entry missing)".to_owned(),
            ));
        };
        let rows = self.db.list_shared_files().await?;
        let config = ClientConfig::new(&self.settings.username, password, server_addr)
            .with_listen_port(self.settings.listen_port)
            .with_shares(share_index_from_rows(&rows));
        let session = Session::connect(config).await?;
        self.session = Some(session);
        Ok(())
    }

    pub async fn disconnect(&mut self) {
        for flag in self
            .active_downloads
            .values()
            .chain(self.active_uploads.values())
        {
            flag.store(true, Ordering::Relaxed);
        }
        self.session = None;
        let _ = self.transfers.recover().await;
    }

    pub async fn search_start(&mut self, filters: SearchFilters) -> Result<SearchTab, CoreError> {
        let query = filters.wire_query();
        let tab = self.search.start(filters).await?;
        let Some(session) = self.session.as_mut() else {
            let _ = self.search.stop(tab.id).await;
            return Err(CoreError::NotConnected);
        };
        match session.search(&query).await {
            Ok(token) => {
                self.search.attach_token(tab.id, token).await?;
                self.search
                    .tab(tab.id)
                    .cloned()
                    .ok_or_else(|| CoreError::NotFound("search".to_owned()))
            }
            Err(err) => {
                let _ = self.search.stop(tab.id).await;
                Err(err)
            }
        }
    }

    pub async fn search_stop(&mut self, id: i64) -> Result<bool, CoreError> {
        self.search.stop(id).await
    }

    pub async fn browse_user(&mut self, username: &str) -> Result<(), CoreError> {
        self.send_peer(username, PeerMessage::GetShareFileList)
            .await
    }

    pub async fn browse_folder(&mut self, username: &str, folder: &str) -> Result<u32, CoreError> {
        let token = self.allocate_token();
        self.send_peer(
            username,
            PeerMessage::FolderContentsRequest {
                token,
                folder: folder.to_owned(),
            },
        )
        .await?;
        Ok(token)
    }

    pub async fn next_event(&mut self, wait: Duration) -> Result<Option<EngineEvent>, CoreError> {
        if let Err(err) = self.maybe_background_scan().await {
            tracing::warn!(error = %err, "background share scan failed");
        }
        loop {
            enum Poll {
                Session(Result<SessionEvent, CoreError>),
                Transfer(Option<TransferTaskEvent>),
                Progress(Option<i64>),
                Timeout,
            }
            let poll = if let Some(session) = self.session.as_mut() {
                tokio::select! {
                    result = session.next_event(wait) => Poll::Session(result),
                    event = self.transfer_rx.recv() => Poll::Transfer(event),
                    progress = self.progress_rx.recv() => Poll::Progress(progress),
                }
            } else {
                tokio::select! {
                    _ = tokio::time::sleep(wait) => Poll::Timeout,
                    event = self.transfer_rx.recv() => Poll::Transfer(event),
                    progress = self.progress_rx.recv() => Poll::Progress(progress),
                }
            };
            match poll {
                Poll::Timeout => return Ok(None),
                Poll::Session(Ok(event)) => {
                    if let Some(event) = self.handle_session_event(event).await? {
                        return Ok(Some(event));
                    }
                }
                Poll::Session(Err(CoreError::Timeout(_))) => return Ok(None),
                Poll::Session(Err(err)) => {
                    self.session = None;
                    return Err(err);
                }
                Poll::Transfer(Some(event)) => {
                    if let Some(event) = self.handle_transfer_event(event).await? {
                        return Ok(Some(event));
                    }
                }
                Poll::Transfer(None) => return Ok(None),
                Poll::Progress(Some(_)) => return self.transfers_event().await,
                Poll::Progress(None) => return Ok(None),
            }
        }
    }
}
