mod common;

use async_trait::async_trait;
use common::{RouterServer, json_fixture, test_http};
use crateseek_metadata::{
    CacheKind, CoverArtProvider, DeezerProvider, FeedsProvider, ItunesProvider, MetadataError,
    MetadataProvider, MetadataService, MusicBrainzProvider, ProviderCapabilities,
};
use std::sync::Arc;
use tempfile::tempdir;

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, MetadataError>) {
    assert!(matches!(result, Err(MetadataError::InvalidInput(_))));
}

async fn expect_unsupported(provider: &dyn MetadataProvider) {
    let error = provider
        .release_preview_url("release-1")
        .await
        .expect_err("unsupported");
    assert!(matches!(
        error,
        MetadataError::Unsupported {
            provider: provider_id,
            capability: "release_preview_url",
        } if provider_id == provider.id()
    ));
}

#[tokio::test]
async fn deezer_release_preview_reads_album_tracks_and_fallback() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/album/9001", json_fixture("deezer_album_preview.json")),
        (
            "/album/9002",
            json_fixture("deezer_album_preview_fallback.json"),
        ),
        (
            "/album/9003",
            json_fixture("deezer_album_preview_empty.json"),
        ),
    ])
    .await;
    let provider = DeezerProvider::with_base_url(Arc::clone(&http), server.url(""));
    assert_eq!(
        provider
            .release_preview_url("9001")
            .await
            .expect("track preview")
            .as_deref(),
        Some("https://cdns-preview-d.dzcdn.net/stream/first.mp3")
    );
    assert_eq!(
        provider
            .release_preview_url("9002")
            .await
            .expect("album fallback")
            .as_deref(),
        Some("https://cdns-preview-album.dzcdn.net/stream/album.mp3")
    );
    assert_eq!(
        provider
            .release_preview_url("9003")
            .await
            .expect("no preview"),
        None
    );
    assert_eq!(
        server.request_targets(),
        ["/album/9001", "/album/9002", "/album/9003"]
    );
    server.shutdown().await;
}

#[tokio::test]
async fn itunes_release_preview_uses_song_lookup_endpoint() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        (
            "/lookup?id=1440833098&entity=song&limit=1",
            json_fixture("itunes_lookup_preview.json"),
        ),
        (
            "/lookup?id=empty&entity=song&limit=1",
            json_fixture("itunes_lookup_preview_empty.json"),
        ),
        (
            "/lookup?id=plain&entity=song&limit=1",
            json_fixture("itunes_lookup_plain.json"),
        ),
    ])
    .await;
    let provider = ItunesProvider::with_base_url(Arc::clone(&http), server.url(""));
    assert_eq!(
        provider
            .release_preview_url("1440833098")
            .await
            .expect("preview")
            .as_deref(),
        Some("https://audio-ssl.itunes.apple.com/itunes-assets/AudioPreview/example.m4a")
    );
    assert_eq!(
        provider.release_preview_url("empty").await.expect("empty"),
        None
    );
    assert_eq!(
        provider.release_preview_url("plain").await.expect("plain"),
        None
    );
    assert_eq!(
        server.request_targets(),
        [
            "/lookup?id=1440833098&entity=song&limit=1",
            "/lookup?id=empty&entity=song&limit=1",
            "/lookup?id=plain&entity=song&limit=1",
        ]
    );
    server.shutdown().await;
}

#[tokio::test]
async fn release_preview_is_unsupported_for_other_providers() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let musicbrainz = MusicBrainzProvider::new(Arc::clone(&http));
    let coverart = CoverArtProvider::new(Arc::clone(&http));
    let feeds = FeedsProvider::new(Arc::clone(&http), Vec::new());
    expect_unsupported(&musicbrainz).await;
    expect_unsupported(&coverart).await;
    expect_unsupported(&feeds).await;
}

struct NonePreviewProvider;

#[async_trait]
impl MetadataProvider for NonePreviewProvider {
    fn id(&self) -> &'static str {
        "deezer"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            preview_url: true,
            ..Default::default()
        }
    }

    async fn release_preview_url(
        &self,
        _release_id: &str,
    ) -> Result<Option<String>, MetadataError> {
        Ok(None)
    }
}

struct StaticPreviewProvider {
    url: String,
}

#[async_trait]
impl MetadataProvider for StaticPreviewProvider {
    fn id(&self) -> &'static str {
        "deezer"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            preview_url: true,
            ..Default::default()
        }
    }

    async fn release_preview_url(
        &self,
        _release_id: &str,
    ) -> Result<Option<String>, MetadataError> {
        Ok(Some(self.url.clone()))
    }
}

#[tokio::test]
async fn service_release_preview_validates_inputs_and_capabilities_offline() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let providers: Vec<Arc<dyn MetadataProvider>> = vec![
        Arc::new(NonePreviewProvider),
        Arc::new(MusicBrainzProvider::new(Arc::clone(&http))),
    ];
    let service = MetadataService::with_providers(providers, Arc::clone(&http));
    assert_invalid(service.release_preview_url("", "1").await);
    assert_invalid(service.release_preview_url("deezer", "").await);
    assert_invalid(service.release_preview_url("deezer", "bad\nid").await);
    assert_invalid(
        service
            .release_preview_url("deezer", &"a".repeat(513))
            .await,
    );
    assert_invalid(service.release_preview_url("missing", "1").await);
    assert_invalid(service.release_preview_url("musicbrainz", "rel").await);
    assert_eq!(
        service
            .release_preview_url("deezer", "1")
            .await
            .expect("no preview"),
        None
    );
    assert_invalid(service.fetch_release_preview("deezer", "1").await);
}

#[tokio::test]
async fn service_release_preview_rejects_non_allowlisted_provider_url() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let provider = StaticPreviewProvider {
        url: "https://evil.example/preview.mp3".to_string(),
    };
    let service = MetadataService::with_providers(vec![Arc::new(provider)], Arc::clone(&http));
    assert_invalid(service.release_preview_url("deezer", "1").await);
    assert_invalid(service.fetch_release_preview("deezer", "1").await);
}

#[tokio::test]
async fn service_fetch_release_preview_uses_validated_url_and_caps_bytes() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let url = "https://cdns-preview-d.dzcdn.net/stream/resolved.mp3";
    let provider = StaticPreviewProvider {
        url: url.to_string(),
    };
    let service = MetadataService::with_providers(vec![Arc::new(provider)], Arc::clone(&http));
    let bytes = vec![1, 2, 3, 4];
    http.cache()
        .write(CacheKind::Metadata, "deezer", url, &bytes)
        .expect("cache write");
    assert_eq!(
        service
            .fetch_release_preview("deezer", "1")
            .await
            .expect("preview"),
        bytes
    );
    let oversized = vec![0_u8; 2 * 1024 * 1024 + 1];
    http.cache()
        .write(CacheKind::Metadata, "deezer", url, &oversized)
        .expect("oversized cache write");
    assert_invalid(service.fetch_release_preview("deezer", "1").await);
}
