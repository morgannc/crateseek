//! Core domain: session, peers, searches, transfers, shares, library, scoring and DB.

#![forbid(unsafe_code)]

mod db;
mod engine;
mod error;
mod peer;
mod search;
mod session;
mod settings;
mod share;
mod shares;
mod transfer_io;
mod transfers;

pub use db::{Database, SearchRow, SharedFileRow};
pub use engine::{DEFAULT_SERVER_ADDR, Engine, EngineEvent, resolve_addr_str, resolve_server_addr};
pub use error::CoreError;
pub use search::{SearchDelta, SearchFilters, SearchManager, SearchResultItem, SearchTab};
pub use session::{ClientConfig, Session, SessionEvent};
pub use settings::{KeyringStore, MemoryPasswordStore, PasswordStore, Settings, SettingsStore};
pub use share::{DEFAULT_SEARCH_RESULT_LIMIT, ShareIndex};
pub use shares::{
    ScanReport, build_share_folders, find_shared_file, folder_contents, normalize_virtual_path,
    path_components, safe_download_name, scan_shares, share_index_from_rows,
};
pub use transfer_io::{DownloadOutcome, UploadOutcome, receive_download, send_upload};
pub use transfers::{
    TransferDirection, TransferManager, TransferRecord, TransferState, partial_path,
};
