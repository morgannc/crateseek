use crate::PeerMessage;
use crate::codec::{Reader, Writer};
use crate::error::ProtocolError;
use crate::file_types::{
    FileSearchResponse, FolderContentsResponse, SharedFileListResponse, TransferDirection,
    UserInfoResponse,
};
use crate::server_response::EncodeResult;

fn compressed_frame(code: u32, data: &[u8]) -> Vec<u8> {
    let mut w = Writer::with_code_u32(code);
    w.write_raw(data);
    w.finish()
}

impl PeerMessage {
    pub fn encode(&self) -> EncodeResult {
        match self {
            Self::SharedFileListResponse(resp) => {
                Ok(compressed_frame(5, &resp.encode_compressed()?))
            }
            Self::FileSearchResponse(resp) => Ok(compressed_frame(9, &resp.encode_compressed()?)),
            Self::FolderContentsResponse(resp) => {
                Ok(compressed_frame(37, &resp.encode_compressed()?))
            }
            other => other.encode_plain(),
        }
    }

    fn encode_plain(&self) -> EncodeResult {
        let mut w = Writer::new();
        match self {
            Self::GetShareFileList => w.write_u32(4),
            Self::UserInfoRequest => w.write_u32(15),
            Self::UserInfoResponse(info) => {
                w.write_u32(16);
                w.write_string(&info.description)?;
                match &info.picture {
                    Some(picture) => {
                        w.write_bool(true);
                        w.write_bytes(picture)?;
                    }
                    None => w.write_bool(false),
                }
                w.write_u32(info.upload_slots);
                w.write_u32(info.queued_uploads);
                w.write_bool(info.slot_available);
                if let Some(permission) = info.upload_permission {
                    w.write_u32(permission);
                }
            }
            Self::FolderContentsRequest { token, folder } => {
                w.write_u32(36);
                w.write_u32(*token);
                w.write_string(folder)?;
            }
            Self::TransferRequest {
                direction,
                token,
                path,
                file_size,
            } => {
                w.write_u32(40);
                w.write_u32(direction.as_u32());
                w.write_u32(*token);
                w.write_string(path)?;
                if *direction == TransferDirection::Upload {
                    let size = file_size.ok_or(ProtocolError::UnexpectedEof)?;
                    w.write_u64(size);
                }
            }
            Self::TransferResponse {
                token,
                allowed,
                reason,
                file_size,
            } => {
                w.write_u32(41);
                w.write_u32(*token);
                w.write_bool(*allowed);
                if !*allowed {
                    let reason = reason.as_deref().ok_or(ProtocolError::UnexpectedEof)?;
                    w.write_string(reason)?;
                } else if let Some(size) = file_size {
                    w.write_u64(*size);
                }
            }
            Self::QueueUpload { path } => {
                w.write_u32(43);
                w.write_string(path)?;
            }
            Self::PlaceInQueueResponse { path, place } => {
                w.write_u32(44);
                w.write_string(path)?;
                w.write_u32(*place);
            }
            Self::UploadFailed { path } => {
                w.write_u32(46);
                w.write_string(path)?;
            }
            Self::UploadDenied { path, reason } => {
                w.write_u32(50);
                w.write_string(path)?;
                w.write_string(reason)?;
            }
            Self::PlaceInQueueRequest { path } => {
                w.write_u32(51);
                w.write_string(path)?;
            }
            Self::UploadQueueNotification => w.write_u32(52),
            Self::SharedFileListResponse(_)
            | Self::FileSearchResponse(_)
            | Self::FolderContentsResponse(_) => {
                return Err(ProtocolError::UnexpectedEof);
            }
        }
        Ok(w.finish())
    }

    pub fn decode(body: &[u8]) -> Result<Self, ProtocolError> {
        let mut r = Reader::new(body);
        let code = r.read_u32()?;
        let kind = "peer";
        match code {
            4 => Ok(Self::GetShareFileList),
            5 => Ok(Self::SharedFileListResponse(
                SharedFileListResponse::decode_compressed(&r.read_rest())?,
            )),
            9 => Ok(Self::FileSearchResponse(
                FileSearchResponse::decode_compressed(&r.read_rest())?,
            )),
            15 => Ok(Self::UserInfoRequest),
            16 => {
                let description = r.read_string()?;
                let picture = if r.read_bool()? {
                    Some(r.read_bytes()?)
                } else {
                    None
                };
                let upload_slots = r.read_u32()?;
                let queued_uploads = r.read_u32()?;
                let slot_available = r.read_bool()?;
                let upload_permission = if r.remaining() >= 4 {
                    Some(r.read_u32()?)
                } else {
                    None
                };
                Ok(Self::UserInfoResponse(UserInfoResponse {
                    description,
                    picture,
                    upload_slots,
                    queued_uploads,
                    slot_available,
                    upload_permission,
                }))
            }
            36 => Ok(Self::FolderContentsRequest {
                token: r.read_u32()?,
                folder: r.read_string()?,
            }),
            37 => Ok(Self::FolderContentsResponse(
                FolderContentsResponse::decode_compressed(&r.read_rest())?,
            )),
            40 => {
                let direction = TransferDirection::parse(r.read_u32()?)?;
                let token = r.read_u32()?;
                let path = r.read_string()?;
                let file_size = if direction == TransferDirection::Upload {
                    Some(r.read_u64()?)
                } else {
                    None
                };
                Ok(Self::TransferRequest {
                    direction,
                    token,
                    path,
                    file_size,
                })
            }
            41 => {
                let token = r.read_u32()?;
                let allowed = r.read_bool()?;
                if allowed {
                    let file_size = if r.remaining() >= 8 {
                        Some(r.read_u64()?)
                    } else {
                        None
                    };
                    Ok(Self::TransferResponse {
                        token,
                        allowed,
                        reason: None,
                        file_size,
                    })
                } else {
                    Ok(Self::TransferResponse {
                        token,
                        allowed,
                        reason: Some(r.read_string()?),
                        file_size: None,
                    })
                }
            }
            43 => Ok(Self::QueueUpload {
                path: r.read_string()?,
            }),
            44 => Ok(Self::PlaceInQueueResponse {
                path: r.read_string()?,
                place: r.read_u32()?,
            }),
            46 => Ok(Self::UploadFailed {
                path: r.read_string()?,
            }),
            50 => Ok(Self::UploadDenied {
                path: r.read_string()?,
                reason: r.read_string()?,
            }),
            51 => Ok(Self::PlaceInQueueRequest {
                path: r.read_string()?,
            }),
            52 => Ok(Self::UploadQueueNotification),
            other => Err(ProtocolError::UnknownCode { kind, code: other }),
        }
    }
}
