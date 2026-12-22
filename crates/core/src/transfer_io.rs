use crate::error::CoreError;
use crate::transfers::{TransferManager, TransferRecord, TransferState, partial_path};
use crateseek_protocol::FileOffset;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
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

fn upload_target_elapsed(total_sent: u64, start_offset: u64, limit_kbps: u32) -> Duration {
    let bytes = total_sent.saturating_sub(start_offset);
    let bytes_per_sec = f64::from(limit_kbps) * 1024.0;
    Duration::from_secs_f64(bytes as f64 / bytes_per_sec)
}

async fn throttle_upload(
    total_sent: u64,
    start_offset: u64,
    speed_limit_kbps: Option<u32>,
    start: tokio::time::Instant,
) {
    let Some(limit_kbps) = speed_limit_kbps.filter(|limit| *limit > 0) else {
        return;
    };
    let target_secs = upload_target_elapsed(total_sent, start_offset, limit_kbps).as_secs_f64();
    let elapsed = start.elapsed().as_secs_f64();
    if target_secs > elapsed {
        tokio::time::sleep(Duration::from_secs_f64(target_secs - elapsed)).await;
    }
}

pub async fn send_upload(
    stream: TcpStream,
    local_path: &str,
    size: u64,
    speed_limit_kbps: Option<u32>,
    cancel: Arc<AtomicBool>,
    manager: &TransferManager,
    transfer_id: i64,
) -> Result<UploadOutcome, CoreError> {
    send_upload_stream(
        stream,
        local_path,
        size,
        speed_limit_kbps,
        cancel,
        manager,
        transfer_id,
    )
    .await
}

async fn send_upload_stream<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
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
    let start = tokio::time::Instant::now();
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
        throttle_upload(sent, offset, speed_limit_kbps, start).await;
        if sent % PERSIST_EVERY < read as u64 {
            manager.update_offset(transfer_id, sent).await?;
        }
    }
    stream.flush().await?;
    let _ = stream.shutdown().await;
    manager.update_offset(transfer_id, sent).await?;
    Ok(UploadOutcome::Completed { bytes_sent: sent })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn upload_throttle_sleep_matches_configured_rate_per_chunk() {
        let limit = 1024;
        let chunk = 16 * 1024;
        let start = tokio::time::Instant::now();
        let mut sent = 0;
        for _ in 0..4 {
            sent += chunk;
            throttle_upload(sent, 0, Some(limit), start).await;
        }
        let expected = Duration::from_secs_f64((4 * chunk) as f64 / (f64::from(limit) * 1024.0));
        assert_eq!(expected, Duration::from_micros(62_500));
        assert_eq!(
            upload_target_elapsed(chunk, 0, limit),
            Duration::from_micros(15_625)
        );
        let elapsed = start.elapsed();
        assert!(
            elapsed >= expected && elapsed < expected + Duration::from_millis(1),
            "elapsed {elapsed:?} expected {expected:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn upload_speed_limit_zero_or_none_is_unlimited() {
        let start = tokio::time::Instant::now();
        for limit in [None, Some(0)] {
            throttle_upload(16 * 1024, 0, limit, start).await;
            throttle_upload(64 * 1024, 0, limit, start).await;
        }
        assert!(start.elapsed() < Duration::from_millis(1));
    }
}
