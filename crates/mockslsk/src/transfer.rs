use crate::path::find_file_source;
use crate::peer::MockPeerConfig;
use crateseek_protocol::{
    ConnectionType, FileOffset, FileTransferInit, PeerInitMessage, write_peer_init,
};
use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

pub(crate) async fn upload_to_client(
    config: MockPeerConfig,
    client_addr: SocketAddr,
    token: u32,
    virtual_path: &str,
    size: u64,
) {
    let Some(source) = find_file_source(&config.file_sources, virtual_path) else {
        return;
    };
    let Ok(mut stream) = TcpStream::connect(client_addr).await else {
        return;
    };
    let init = PeerInitMessage::PeerInit {
        username: config.username.clone(),
        connection_type: ConnectionType::File,
        token: 0,
    };
    if write_peer_init(&mut stream, &init).await.is_err() {
        return;
    }
    if stream
        .write_all(&FileTransferInit { token }.encode())
        .await
        .is_err()
    {
        return;
    }
    let mut offset_bytes = [0u8; 8];
    if timeout(Duration::from_secs(5), stream.read_exact(&mut offset_bytes))
        .await
        .is_err()
    {
        return;
    }
    let Ok(offset) = FileOffset::decode(&offset_bytes) else {
        return;
    };
    let Ok(mut file) = tokio::fs::File::open(&source).await else {
        return;
    };
    if offset.offset > 0 {
        use tokio::io::AsyncSeekExt;
        if file
            .seek(std::io::SeekFrom::Start(offset.offset))
            .await
            .is_err()
        {
            return;
        }
    }
    let interrupt = config
        .interrupt_after
        .filter(|_| !config.interrupt_used.swap(true, Ordering::SeqCst));
    let mut remaining = size.saturating_sub(offset.offset);
    let mut sent: u64 = 0;
    let mut buffer = vec![0u8; 16 * 1024];
    while remaining > 0 {
        let want = usize::try_from(remaining.min(buffer.len() as u64)).unwrap_or(buffer.len());
        let Ok(read) = file.read(&mut buffer[..want]).await else {
            break;
        };
        if read == 0 {
            break;
        }
        let mut chunk = &buffer[..read];
        if let Some(limit) = interrupt {
            let allowed = limit.saturating_sub(sent);
            if allowed == 0 {
                let _ = stream.shutdown().await;
                return;
            }
            if (read as u64) > allowed {
                chunk = &buffer[..usize::try_from(allowed).unwrap_or(0)];
            }
        }
        if stream.write_all(chunk).await.is_err() {
            return;
        }
        sent += chunk.len() as u64;
        remaining -= chunk.len() as u64;
        if let Some(limit) = interrupt
            && sent >= limit
        {
            let _ = stream.flush().await;
            let _ = stream.shutdown().await;
            return;
        }
    }
    let _ = stream.flush().await;
    let _ = stream.shutdown().await;
}
