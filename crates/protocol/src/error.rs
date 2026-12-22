use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unexpected end of input")]
    UnexpectedEof,
    #[error("invalid frame length {0}")]
    InvalidFrameLength(u32),
    #[error("frame of {actual} bytes exceeds maximum {max}")]
    FrameTooLarge { actual: usize, max: usize },
    #[error("decompressed data exceeds maximum {max} bytes")]
    DecompressedTooLarge { max: usize },
    #[error("invalid {kind} message code {code}")]
    UnknownCode { kind: &'static str, code: u32 },
    #[error("invalid boolean value {0}")]
    InvalidBool(u8),
    #[error("invalid connection type {0:?}")]
    InvalidConnectionType(String),
    #[error("invalid transfer direction {0}")]
    InvalidTransferDirection(u32),
    #[error("invalid string/bytes length {0}")]
    InvalidLength(u32),
    #[error("invalid count {count} for {kind}")]
    InvalidCount { kind: &'static str, count: u32 },
    #[error("string or bytes too large: {actual} bytes (max {max})")]
    FieldTooLarge { actual: usize, max: usize },
    #[error("invalid distributed search identifier {0}")]
    InvalidDistributedIdentifier(u32),
    #[error("invalid login checksum")]
    InvalidChecksum,
    #[error("compression error: {0}")]
    Compression(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}
