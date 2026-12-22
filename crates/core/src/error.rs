use crateseek_protocol::ProtocolError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("timeout during {0}")]
    Timeout(&'static str),
    #[error("login rejected: {reason}")]
    LoginRejected {
        reason: String,
        detail: Option<String>,
    },
    #[error("server closed connection")]
    ServerClosed,
    #[error("connection closed")]
    ConnectionClosed,
    #[error("unexpected server message: {0}")]
    UnexpectedServerMessage(&'static str),
    #[error("logged in elsewhere")]
    LoggedInElsewhere,
    #[error("peer connection closed")]
    ChannelClosed,
}
