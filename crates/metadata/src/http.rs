use crate::cache::{CacheKind, DiskCache};
use crate::error::MetadataError;
use reqwest::Client;
use serde::de::DeserializeOwned;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::time::Instant;
use tracing::warn;

pub const USER_AGENT: &str = "Crateseek/0.1.0 (https://github.com/crateseek/crateseek)";
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(500);
pub const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

pub struct HttpClient {
    client: Client,
    cache: DiskCache,
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl HttpClient {
    pub fn new(cache: DiskCache) -> Result<Self, MetadataError> {
        Self::with_options(cache, DEFAULT_TIMEOUT, DEFAULT_MIN_INTERVAL)
    }

    pub fn with_rate_limit(
        cache: DiskCache,
        min_interval: Duration,
    ) -> Result<Self, MetadataError> {
        Self::with_options(cache, DEFAULT_TIMEOUT, min_interval)
    }

    pub fn with_options(
        cache: DiskCache,
        timeout: Duration,
        min_interval: Duration,
    ) -> Result<Self, MetadataError> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(timeout)
            .timeout(timeout)
            .build()?;
        Ok(Self {
            client,
            cache,
            min_interval,
            last_request: Mutex::new(None),
        })
    }

    pub fn cache(&self) -> &DiskCache {
        &self.cache
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        provider: &str,
        url: &str,
        kind: CacheKind,
    ) -> Result<T, MetadataError> {
        let bytes = self.get_bytes(provider, url, kind).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub async fn get_bytes(
        &self,
        provider: &str,
        url: &str,
        kind: CacheKind,
    ) -> Result<Vec<u8>, MetadataError> {
        if let Some(bytes) = self.cache.read_fresh(kind, provider, url) {
            return Ok(bytes);
        }
        match self.fetch(url).await {
            Ok(bytes) => {
                if let Err(error) = self.cache.write(kind, provider, url, &bytes) {
                    warn!(provider, %error, "failed to write metadata cache");
                }
                Ok(bytes)
            }
            Err(error) => {
                if let Some(stale) = self.cache.read_stale(provider, url) {
                    warn!(provider, %error, "using stale cached response");
                    Ok(stale)
                } else {
                    Err(error)
                }
            }
        }
    }

    async fn fetch(&self, url: &str) -> Result<Vec<u8>, MetadataError> {
        self.throttle().await;
        let response = self.client.get(url).send().await?;
        if let Some(length) = response.content_length()
            && length > MAX_RESPONSE_BYTES as u64
        {
            return Err(MetadataError::InvalidInput(format!(
                "response body exceeds {MAX_RESPONSE_BYTES} bytes"
            )));
        }
        let mut response = response.error_for_status()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
                return Err(MetadataError::InvalidInput(format!(
                    "response body exceeds {MAX_RESPONSE_BYTES} bytes"
                )));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    async fn throttle(&self) {
        if self.min_interval.is_zero() {
            return;
        }
        let mut last = self.last_request.lock().await;
        if let Some(previous) = *last {
            let elapsed = previous.elapsed();
            if elapsed < self.min_interval {
                tokio::time::sleep(self.min_interval - elapsed).await;
            }
        }
        *last = Some(Instant::now());
    }
}
