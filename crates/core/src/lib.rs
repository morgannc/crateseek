//! Core domain: session, peers, searches, transfers, shares, library, scoring and DB.

#![forbid(unsafe_code)]

mod analysis;
mod db;
mod engine;
mod error;
mod follows;
mod metadata_cache;
mod paths;
mod peer;
mod playlist_import;
mod playlist_m3u;
mod playlists;
mod score;
mod search;
mod session;
mod settings;
mod share;
mod shares;
mod transfer_io;
mod transfers;
mod wishlist;

pub use analysis::{
    AnalysisStore, BPM_CONFIDENCE_ANALYSIS, BPM_CONFIDENCE_MANUAL, BPM_CONFIDENCE_PROVIDER,
    BPM_CONFIDENCE_TAG, BPM_SOURCE_ANALYSIS, BPM_SOURCE_MANUAL, BPM_SOURCE_PROVIDER,
    BPM_SOURCE_TAG, BpmResolution, KEY_SOURCE_MANUAL, TrackAnalysis, file_hash, resolve_bpm,
};
pub use db::{Database, SearchRow, SharedFileRow};
pub use engine::{DEFAULT_SERVER_ADDR, Engine, EngineEvent, resolve_addr_str, resolve_server_addr};
pub use error::CoreError;
pub use follows::{
    FOLLOW_CHECK_INTERVAL_SECS, Follow, FollowKind, FollowManager, FollowRelease, NewReleaseEvent,
};
pub use metadata_cache::{MetadataCache, MetadataCacheEntry};
pub use paths::{expand_tilde, expand_tilde_with_home, resolve_existing_path};
pub use playlist_m3u::render_m3u8;
pub use playlists::{NewPlaylistItem, Playlist, PlaylistItem, PlaylistManager};
pub use score::{
    LOSSLESS_FORMATS, LOSSLESS_MAX_BITRATE_KBPS, LOSSLESS_MIN_BITRATE_KBPS,
    QUALITY_AVAILABILITY_WEIGHT, QUALITY_CONSISTENCY_WEIGHT, QUALITY_DISCLAIMER,
    QUALITY_FORMAT_WEIGHT, QUALITY_FREE_SLOT_WEIGHT, QUALITY_MAX_QUEUE, QUALITY_MAX_SCORE,
    QUALITY_MISSING_CONSISTENCY, QUALITY_QUEUE_WEIGHT, QUALITY_SPEED_WEIGHT,
    QUALITY_UPLOAD_SPEED_REFERENCE, QualityScore, QualitySignals, compute_quality_score,
    has_v0_marker, is_lossless,
};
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
pub use wishlist::{NewWishlistItem, WishlistItem, WishlistManager, wishlist_search_query};
