use thiserror::Error;

#[derive(Debug, Error)]
pub enum MetadataError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("http request failed: {0}")]
    Http(reqwest::Error),
    #[error("request timed out")]
    Timeout,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("provider {provider} does not support {capability}")]
    Unsupported {
        provider: &'static str,
        capability: &'static str,
    },
    #[error("cache error: {0}")]
    Cache(String),
}

impl From<reqwest::Error> for MetadataError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else {
            Self::Http(error)
        }
    }
}
