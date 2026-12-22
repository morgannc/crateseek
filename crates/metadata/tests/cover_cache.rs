mod common;

use async_trait::async_trait;
use common::{Response, TestServer};
use crateseek_metadata::{
    CacheKind, CoverArt, DiskCache, HttpClient, MetadataError, MetadataProvider, MetadataService,
    ProviderCapabilities,
};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tempfile::tempdir;

struct StaleCoverProvider {
    url: String,
}

#[async_trait]
impl MetadataProvider for StaleCoverProvider {
    fn id(&self) -> &'static str {
        "coverart"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            cover: true,
            ..Default::default()
        }
    }

    async fn cover(&self, _release_id: &str) -> Result<Option<CoverArt>, MetadataError> {
        Ok(Some(CoverArt {
            url: self.url.clone(),
            ..Default::default()
        }))
    }
}

#[tokio::test]
async fn cover_uses_stale_cache_when_server_fails_or_stops() {
    let dir = tempdir().expect("tempdir");
    let server = TestServer::start(Response {
        status: 500,
        content_type: "text/plain".into(),
        body: b"error".to_vec(),
        delay: Duration::ZERO,
    })
    .await;
    let url = server.url("/stale.jpg");
    let old = SystemTime::now() - Duration::from_secs(40 * 24 * 60 * 60);
    DiskCache::new(dir.path())
        .write_with_now(
            CacheKind::Cover,
            "coverart",
            &url,
            &common::jpeg_bytes(),
            old,
        )
        .expect("stale write");
    let http = Arc::new(
        HttpClient::with_options(
            DiskCache::new(dir.path()),
            Duration::from_secs(2),
            Duration::ZERO,
        )
        .expect("http"),
    );
    let service = MetadataService::with_providers(vec![Arc::new(StaleCoverProvider { url })], http);
    let first = service
        .fetch_cover_image("coverart", "1")
        .await
        .expect("cover");
    assert_eq!(first.mime, "image/jpeg");
    server.shutdown().await;
    let second = service
        .fetch_cover_image("coverart", "1")
        .await
        .expect("cover");
    assert_eq!(second.mime, "image/jpeg");
}
