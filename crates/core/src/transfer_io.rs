use crate::error::CoreError;
use crate::transfers::{TransferManager, TransferRecord, TransferState, partial_path};
use crateseek_protocol::FileOffset;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const BUFFER_SIZE: usize = 16 * 1024;
const PERSIST_EVERY: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadOutcome {
    Completed { offset: u64 },
    Paused { offset: u64 },
    Interrupted { offset: u64 },
    Cancelled { offset: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadOutcome {
    Completed { bytes_sent: u64 },
    Cancelled { bytes_sent: u64 },
}

#[allow(clippy::too_many_arguments)]
pub async fn receive_download(
    mut stream: TcpStream,
    record: &TransferRecord,
    cancel: Arc<AtomicBool>,
    manager: &TransferManager,
) -> Result<DownloadOutcome, CoreError> {
    let partial = partial_path(&record.local_path);
    if let Some(parent) = partial.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let file = tokio::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&partial)
        .await?;
    let existing_len = file.metadata().await?.len();
    let mut offset = existing_len.min(record.size);
    file.set_len(offset).await?;
    drop(file);
    manager.update_offset(record.id, offset).await?;

    let offset_msg = FileOffset { offset }.encode();
    stream.write_all(&offset_msg).await?;
    stream.flush().await?;

    let mut file = tokio::fs::OpenOptions::new()
        .append(true)
        .open(&partial)
        .await?;
    let mut buffer = vec![0u8; BUFFER_SIZE];
    let mut last_persist = offset;
    while offset < record.size {
        if cancel.load(Ordering::Relaxed) {
            manager.update_offset(record.id, offset).await?;
            return Ok(DownloadOutcome::Cancelled { offset });
        }
        let remaining = record.size - offset;
        let want = usize::try_from(remaining.min(BUFFER_SIZE as u64)).unwrap_or(BUFFER_SIZE);
        let read = stream.read(&mut buffer[..want]).await?;
        if read == 0 {
            manager.update_offset(record.id, offset).await?;
            return Ok(DownloadOutcome::Interrupted { offset });
        }
        file.write_all(&buffer[..read]).await?;
        offset += read as u64;
        if offset.saturating_sub(last_persist) >= PERSIST_EVERY {
            file.flush().await?;
            manager.update_offset(record.id, offset).await?;
            last_persist = offset;
        }
    }
    file.flush().await?;
    file.sync_all().await?;
    drop(file);
    if cancel.load(Ordering::Relaxed) {
        manager.update_offset(record.id, offset).await?;
        return Ok(DownloadOutcome::Cancelled { offset });
    }
    if let Some(final_path) = Path::new(&record.local_path).parent() {
        tokio::fs::create_dir_all(final_path).await?;
    }
    tokio::fs::rename(&partial, &record.local_path).await?;
    manager
        .update_state(record.id, &TransferState::Completed, Some(offset), None)
        .await?;
    Ok(DownloadOutcome::Completed { offset })
}

pub async fn send_upload(
    mut stream: TcpStream,
    local_path: &str,
    size: u64,
    speed_limit_kbps: Option<u32>,
    cancel: Arc<AtomicBool>,
    manager: &TransferManager,
    transfer_id: i64,
) -> Result<UploadOutcome, CoreError> {
    let mut offset_bytes = [0u8; 8];
    tokio::time::timeout(
        Duration::from_secs(10),
        stream.read_exact(&mut offset_bytes),
    )
    .await
    .map_err(|_| CoreError::Timeout("file offset"))??;
    let offset = FileOffset::decode(&offset_bytes)?.offset;
    let mut file = tokio::fs::File::open(local_path).await?;
    if offset > 0 {
        use tokio::io::AsyncSeekExt;
        file.seek(std::io::SeekFrom::Start(offset.min(size)))
            .await?;
    }
    let mut sent = offset.min(size);
    let start = Instant::now();
    let mut buffer = vec![0u8; BUFFER_SIZE];
    while sent < size {
        if cancel.load(Ordering::Relaxed) {
            manager.update_offset(transfer_id, sent).await?;
            return Ok(UploadOutcome::Cancelled { bytes_sent: sent });
        }
        let remaining = size - sent;
        let want = usize::try_from(remaining.min(BUFFER_SIZE as u64)).unwrap_or(BUFFER_SIZE);
        let read = file.read(&mut buffer[..want]).await?;
        if read == 0 {
            break;
        }
        stream.write_all(&buffer[..read]).await?;
        sent += read as u64;
        if let Some(limit_kbps) = speed_limit_kbps
            && limit_kbps > 0
        {
            let target_secs =
                (sent.saturating_sub(offset) as f64 * 8.0) / (f64::from(limit_kbps) * 1000.0);
            let elapsed = start.elapsed().as_secs_f64();
            if target_secs > elapsed {
                let wait = Duration::from_secs_f64(target_secs - elapsed);
                tokio::time::sleep(wait).await;
            }
        }
        if sent % PERSIST_EVERY < read as u64 {
            manager.update_offset(transfer_id, sent).await?;
        }
    }
    stream.flush().await?;
    let _ = stream.shutdown().await;
    manager.update_offset(transfer_id, sent).await?;
    Ok(UploadOutcome::Completed { bytes_sent: sent })
}
