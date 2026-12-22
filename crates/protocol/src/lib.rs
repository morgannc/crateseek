//! Soulseek wire protocol: framing, codecs and message types.
//!
//! This crate performs no I/O beyond async streams.

#![forbid(unsafe_code)]

mod codec;
mod error;
mod file_types;
mod frames;
mod peer;
mod peer_types;
mod server_request;
mod server_response;

pub use codec::{
    MAX_BYTES_SIZE, MAX_COLLECTION_ITEMS, MAX_DECOMPRESSED_SIZE, MAX_FRAME_SIZE, MAX_STRING_SIZE,
};
pub use error::ProtocolError;
pub use file_types::{
    FileAttribute, FileSearchResponse, FolderContentsResponse, ShareFolder, SharedFile,
    SharedFileListResponse, TransferDirection, UserInfoResponse,
};
pub use frames::{
    read_distributed_message, read_peer_init, read_peer_message, read_raw_frame,
    read_server_request, read_server_response, write_distributed_message, write_peer_init,
    write_peer_message, write_raw_frame, write_server_request, write_server_response,
};
pub use peer_types::{
    DistributedMessage, DistributedSearch, FileOffset, FileTransferInit, PeerInitMessage,
    PeerMessage,
};
pub use server_request::{
    LoginRequest, ServerRequest, default_login, login_checksum, password_checksum,
};
pub use server_response::{
    ConnectToPeerResponse, ConnectionType, LoginResponse, ParentCandidate, PeerAddress,
    ServerResponse,
};

pub const CLIENT_MAJOR_VERSION: u32 = 177;
pub const CLIENT_MINOR_VERSION: u32 = 1;
