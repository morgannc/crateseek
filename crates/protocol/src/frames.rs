use crate::error::ProtocolError;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::{
    DistributedMessage, PeerInitMessage, PeerMessage, ServerRequest, ServerResponse,
    codec::MAX_FRAME_SIZE,
};

async fn read_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    min_len: usize,
) -> Result<Option<Vec<u8>>, ProtocolError> {
    let mut len_bytes = [0u8; 4];
    match reader.read(&mut len_bytes[..1]).await? {
        0 => return Ok(None),
        1 => {}
        _ => return Err(ProtocolError::UnexpectedEof),
    }
    reader
        .read_exact(&mut len_bytes[1..])
        .await
        .map_err(map_eof)?;
    let len = u32::from_le_bytes(len_bytes);
    let len_usize = usize::try_from(len).map_err(|_| ProtocolError::InvalidFrameLength(len))?;
    if len_usize < min_len {
        return Err(ProtocolError::InvalidFrameLength(len));
    }
    if len_usize > MAX_FRAME_SIZE {
        return Err(ProtocolError::FrameTooLarge {
            actual: len_usize,
            max: MAX_FRAME_SIZE,
        });
    }
    let mut body = vec![0u8; len_usize];
    reader.read_exact(&mut body).await.map_err(map_eof)?;
    Ok(Some(body))
}

async fn write_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    body: &[u8],
) -> Result<(), ProtocolError> {
    if body.len() > MAX_FRAME_SIZE {
        return Err(ProtocolError::FrameTooLarge {
            actual: body.len(),
            max: MAX_FRAME_SIZE,
        });
    }
    let len = u32::try_from(body.len()).map_err(|_| ProtocolError::FrameTooLarge {
        actual: body.len(),
        max: MAX_FRAME_SIZE,
    })?;
    writer.write_all(&len.to_le_bytes()).await?;
    writer.write_all(body).await?;
    writer.flush().await?;
    Ok(())
}

fn map_eof(err: std::io::Error) -> ProtocolError {
    if err.kind() == std::io::ErrorKind::UnexpectedEof {
        ProtocolError::UnexpectedEof
    } else {
        ProtocolError::Io(err)
    }
}

pub async fn read_server_request<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<ServerRequest>, ProtocolError> {
    match read_frame(reader, 4).await? {
        Some(body) => Ok(Some(ServerRequest::decode(&body)?)),
        None => Ok(None),
    }
}

pub async fn write_server_request<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg: &ServerRequest,
) -> Result<(), ProtocolError> {
    write_frame(writer, &msg.encode()?).await
}

pub async fn read_server_response<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<ServerResponse>, ProtocolError> {
    match read_frame(reader, 4).await? {
        Some(body) => Ok(Some(ServerResponse::decode(&body)?)),
        None => Ok(None),
    }
}

pub async fn write_server_response<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg: &ServerResponse,
) -> Result<(), ProtocolError> {
    write_frame(writer, &msg.encode()?).await
}

pub async fn read_peer_init<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<PeerInitMessage>, ProtocolError> {
    match read_frame(reader, 1).await? {
        Some(body) => Ok(Some(PeerInitMessage::decode(&body)?)),
        None => Ok(None),
    }
}

pub async fn write_peer_init<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg: &PeerInitMessage,
) -> Result<(), ProtocolError> {
    write_frame(writer, &msg.encode()?).await
}

pub async fn read_peer_message<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<PeerMessage>, ProtocolError> {
    match read_frame(reader, 4).await? {
        Some(body) => Ok(Some(PeerMessage::decode(&body)?)),
        None => Ok(None),
    }
}

pub async fn write_peer_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg: &PeerMessage,
) -> Result<(), ProtocolError> {
    write_frame(writer, &msg.encode()?).await
}

pub async fn read_distributed_message<R: AsyncRead + Unpin>(
    reader: &mut R,
) -> Result<Option<DistributedMessage>, ProtocolError> {
    match read_frame(reader, 1).await? {
        Some(body) => Ok(Some(DistributedMessage::decode(&body)?)),
        None => Ok(None),
    }
}

pub async fn write_distributed_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    msg: &DistributedMessage,
) -> Result<(), ProtocolError> {
    write_frame(writer, &msg.encode()?).await
}

pub async fn read_raw_frame<R: AsyncRead + Unpin>(
    reader: &mut R,
    min_len: usize,
) -> Result<Option<Vec<u8>>, ProtocolError> {
    read_frame(reader, min_len).await
}

pub async fn write_raw_frame<W: AsyncWrite + Unpin>(
    writer: &mut W,
    body: &[u8],
) -> Result<(), ProtocolError> {
    write_frame(writer, body).await
}
