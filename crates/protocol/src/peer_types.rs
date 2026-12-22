use crate::file_types::{
    FileSearchResponse, FolderContentsResponse, SharedFileListResponse, TransferDirection,
    UserInfoResponse,
};
use crate::server_response::EncodeResult;
use crate::{ConnectionType, ProtocolError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerMessage {
    GetShareFileList,
    SharedFileListResponse(SharedFileListResponse),
    FileSearchResponse(FileSearchResponse),
    UserInfoRequest,
    UserInfoResponse(UserInfoResponse),
    FolderContentsRequest {
        token: u32,
        folder: String,
    },
    FolderContentsResponse(FolderContentsResponse),
    TransferRequest {
        direction: TransferDirection,
        token: u32,
        path: String,
        file_size: Option<u64>,
    },
    TransferResponse {
        token: u32,
        allowed: bool,
        reason: Option<String>,
        file_size: Option<u64>,
    },
    QueueUpload {
        path: String,
    },
    PlaceInQueueResponse {
        path: String,
        place: u32,
    },
    UploadFailed {
        path: String,
    },
    UploadDenied {
        path: String,
        reason: String,
    },
    PlaceInQueueRequest {
        path: String,
    },
    UploadQueueNotification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerInitMessage {
    PierceFireWall {
        token: u32,
    },
    PeerInit {
        username: String,
        connection_type: ConnectionType,
        token: u32,
    },
}

impl PeerInitMessage {
    pub fn encode(&self) -> EncodeResult {
        let mut w = crate::codec::Writer::new();
        match self {
            Self::PierceFireWall { token } => {
                w.write_u8(0);
                w.write_u32(*token);
            }
            Self::PeerInit {
                username,
                connection_type,
                token,
            } => {
                w.write_u8(1);
                w.write_string(username)?;
                w.write_string(connection_type.as_str())?;
                w.write_u32(*token);
            }
        }
        Ok(w.finish())
    }

    pub fn decode(body: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = crate::codec::Reader::new(body);
        match r.read_u8()? {
            0 => Ok(Self::PierceFireWall {
                token: r.read_u32()?,
            }),
            1 => Ok(Self::PeerInit {
                username: r.read_string()?,
                connection_type: ConnectionType::parse(&r.read_string()?)?,
                token: r.read_u32()?,
            }),
            other => Err(ProtocolError::UnknownCode {
                kind: "peer init",
                code: u32::from(other),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DistributedMessage {
    Ping,
    Search(DistributedSearch),
    BranchLevel(i32),
    BranchRoot(String),
    ChildDepth(u32),
    EmbeddedMessage {
        distrib_code: u8,
        distrib_payload: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributedSearch {
    pub identifier: u32,
    pub username: String,
    pub token: u32,
    pub query: String,
}

impl DistributedSearch {
    pub fn new(username: impl Into<String>, token: u32, query: impl Into<String>) -> Self {
        Self {
            identifier: 49,
            username: username.into(),
            token,
            query: query.into(),
        }
    }
}

impl DistributedMessage {
    pub fn encode(&self) -> EncodeResult {
        let mut w = crate::codec::Writer::new();
        match self {
            Self::Ping => w.write_u8(0),
            Self::Search(search) => {
                w.write_u8(3);
                w.write_u32(search.identifier);
                w.write_string(&search.username)?;
                w.write_u32(search.token);
                w.write_string(&search.query)?;
            }
            Self::BranchLevel(level) => {
                w.write_u8(4);
                w.write_i32(*level);
            }
            Self::BranchRoot(root) => {
                w.write_u8(5);
                w.write_string(root)?;
            }
            Self::ChildDepth(depth) => {
                w.write_u8(7);
                w.write_u32(*depth);
            }
            Self::EmbeddedMessage {
                distrib_code,
                distrib_payload,
            } => {
                w.write_u8(93);
                w.write_u8(*distrib_code);
                w.write_raw(distrib_payload);
            }
        }
        Ok(w.finish())
    }

    pub fn decode(body: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = crate::codec::Reader::new(body);
        match r.read_u8()? {
            0 => Ok(Self::Ping),
            3 => {
                let identifier = r.read_u32()?;
                if identifier != 49 {
                    return Err(ProtocolError::InvalidDistributedIdentifier(identifier));
                }
                Ok(Self::Search(DistributedSearch {
                    identifier,
                    username: r.read_string()?,
                    token: r.read_u32()?,
                    query: r.read_string()?,
                }))
            }
            4 => Ok(Self::BranchLevel(r.read_i32()?)),
            5 => Ok(Self::BranchRoot(r.read_string()?)),
            7 => Ok(Self::ChildDepth(r.read_u32()?)),
            93 => Ok(Self::EmbeddedMessage {
                distrib_code: r.read_u8()?,
                distrib_payload: r.read_rest(),
            }),
            other => Err(ProtocolError::UnknownCode {
                kind: "distributed",
                code: u32::from(other),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTransferInit {
    pub token: u32,
}

impl FileTransferInit {
    pub fn encode(&self) -> Vec<u8> {
        self.token.to_le_bytes().to_vec()
    }

    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() != 4 {
            return Err(ProtocolError::InvalidFrameLength(data.len() as u32));
        }
        let bytes: [u8; 4] = data.try_into().map_err(|_| ProtocolError::UnexpectedEof)?;
        Ok(Self {
            token: u32::from_le_bytes(bytes),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOffset {
    pub offset: u64,
}

impl FileOffset {
    pub fn encode(&self) -> Vec<u8> {
        self.offset.to_le_bytes().to_vec()
    }

    pub fn decode(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() != 8 {
            return Err(ProtocolError::InvalidFrameLength(data.len() as u32));
        }
        let bytes: [u8; 8] = data.try_into().map_err(|_| ProtocolError::UnexpectedEof)?;
        Ok(Self {
            offset: u64::from_le_bytes(bytes),
        })
    }
}
