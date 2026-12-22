use crate::error::MetadataError;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HEADER_BYTES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheKind {
    Metadata,
    News,
    Cover,
}

impl CacheKind {
    pub fn ttl(self) -> Duration {
        match self {
            CacheKind::Metadata => Duration::from_secs(30 * 24 * 60 * 60),
            CacheKind::Cover => Duration::from_secs(30 * 24 * 60 * 60),
            CacheKind::News => Duration::from_secs(6 * 60 * 60),
        }
    }
}

pub fn cache_key(provider: &str, url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(provider.as_bytes());
    hasher.update(url.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

#[derive(Debug, Clone)]
pub struct DiskCache {
    root: PathBuf,
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl DiskCache {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn entry_path(&self, provider: &str, url: &str) -> PathBuf {
        self.root.join(cache_key(provider, url))
    }

    pub fn read_fresh(&self, kind: CacheKind, provider: &str, url: &str) -> Option<Vec<u8>> {
        self.read_fresh_with_now(kind, provider, url, SystemTime::now())
    }

    pub fn read_fresh_with_now(
        &self,
        kind: CacheKind,
        provider: &str,
        url: &str,
        now: SystemTime,
    ) -> Option<Vec<u8>> {
        let (stored_at, data) = self.read_entry(provider, url)?;
        let now_secs = epoch_secs(now);
        let age = now_secs.saturating_sub(stored_at);
        if age < kind.ttl().as_secs() {
            Some(data)
        } else {
            None
        }
    }

    pub fn read_stale(&self, provider: &str, url: &str) -> Option<Vec<u8>> {
        self.read_entry(provider, url).map(|(_, data)| data)
    }

    pub fn write(
        &self,
        kind: CacheKind,
        provider: &str,
        url: &str,
        bytes: &[u8],
    ) -> Result<(), MetadataError> {
        self.write_with_now(kind, provider, url, bytes, SystemTime::now())
    }

    pub fn write_with_now(
        &self,
        _kind: CacheKind,
        provider: &str,
        url: &str,
        bytes: &[u8],
        now: SystemTime,
    ) -> Result<(), MetadataError> {
        fs::create_dir_all(&self.root)
            .map_err(|err| MetadataError::Cache(format!("create cache dir: {err}")))?;
        let stored_at = epoch_secs(now);
        let mut payload = Vec::with_capacity(HEADER_BYTES + bytes.len());
        payload.extend_from_slice(&stored_at.to_be_bytes());
        payload.extend_from_slice(bytes);
        let destination = self.entry_path(provider, url);
        let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp = self
            .root
            .join(format!(".tmp-{}-{counter}", std::process::id()));
        fs::write(&temp, &payload)
            .map_err(|err| MetadataError::Cache(format!("write cache temp: {err}")))?;
        if let Err(err) = fs::rename(&temp, &destination) {
            let _ = fs::remove_file(&temp);
            return Err(MetadataError::Cache(format!("rename cache file: {err}")));
        }
        Ok(())
    }

    fn read_entry(&self, provider: &str, url: &str) -> Option<(u64, Vec<u8>)> {
        let bytes = fs::read(self.entry_path(provider, url)).ok()?;
        if bytes.len() < HEADER_BYTES {
            return None;
        }
        let header: [u8; HEADER_BYTES] = bytes[..HEADER_BYTES].try_into().ok()?;
        let stored_at = u64::from_be_bytes(header);
        Some((stored_at, bytes[HEADER_BYTES..].to_vec()))
    }
}

fn epoch_secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
