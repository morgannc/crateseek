//! In-process Soulseek server and peer for integration tests.

#![forbid(unsafe_code)]

mod config;
mod distributed;
mod path;
mod peer;
mod peer_session;
mod server;
mod transfer;

use crateseek_protocol::ProtocolError;
use thiserror::Error;

pub use config::{LoginFailure, MockServerConfig};
pub use peer::{FanoutCommand, MockPeer, MockPeerConfig, PeerMode};
pub use server::MockServer;

#[derive(Debug, Error)]
pub enum MockError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("client {0} is not connected")]
    NotConnected(String),
    #[error("client channel closed")]
    ChannelClosed,
}
