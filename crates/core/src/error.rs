use crateseek_protocol::ProtocolError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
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
    #[error("not connected")]
    NotConnected,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("transfer error: {0}")]
    Transfer(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("task join error: {0}")]
    Join(#[from] tokio::task::JoinError),
}
