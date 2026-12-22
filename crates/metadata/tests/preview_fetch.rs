mod common;

use common::test_http;
use crateseek_metadata::{
    CacheKind, DeezerProvider, HttpClient, ItunesProvider, MetadataError, MetadataProvider,
    MetadataService,
};
use std::sync::Arc;
use tempfile::tempdir;

fn service(dir: &tempfile::TempDir) -> (MetadataService, Arc<HttpClient>) {
    let http = test_http(dir);
    let providers: Vec<Arc<dyn MetadataProvider>> = vec![
        Arc::new(DeezerProvider::new(Arc::clone(&http))),
        Arc::new(ItunesProvider::new(Arc::clone(&http))),
    ];
    (
        MetadataService::with_providers(providers, Arc::clone(&http)),
        http,
    )
}

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, MetadataError>) {
    assert!(matches!(result, Err(MetadataError::InvalidInput(_))));
}

#[tokio::test]
async fn fetch_preview_accepts_realistic_urls_from_cache() {
    let dir = tempdir().expect("tempdir");
    let (service, http) = service(&dir);
    let cases = [
        (
            "deezer",
            "https://cdns-preview-d.dzcdn.net/stream/c-dae1f2f3.mp3",
        ),
        (
            "deezer",
            "https://cdns-preview-8.dzcdn.net/stream/c-abcdef123.mp3?cid=1",
        ),
        (
            "itunes",
            "https://audio-ssl.itunes.apple.com/itunes-assets/AudioPreview/v4/ab/cd/preview.m4a",
        ),
        ("itunes", "https://is1-ssl.mzstatic.com/audio/preview.m4a"),
    ];
    for (provider, url) in cases {
        let bytes = vec![1, 2, 3, 4];
        http.cache()
            .write(CacheKind::Metadata, provider, url, &bytes)
            .expect("cache write");
        let fetched = service
            .fetch_preview(provider, url)
            .await
            .expect("cached preview");
        assert_eq!(fetched, bytes);
    }
}

#[tokio::test]
async fn fetch_preview_rejects_unsafe_urls() {
    let dir = tempdir().expect("tempdir");
    let (service, _http) = service(&dir);
    let invalid = [
        (
            "deezer",
            "http://cdns-preview-d.dzcdn.net/stream/a.mp3".to_string(),
        ),
        ("deezer", "https://evil.example/stream/a.mp3".to_string()),
        (
            "deezer",
            "https://cdns-preview-d.dzcdn.net.evil.example/a.mp3".to_string(),
        ),
        (
            "deezer",
            "https://user:pass@cdns-preview-d.dzcdn.net/stream/a.mp3".to_string(),
        ),
        (
            "deezer",
            "https://user@cdns-preview-d.dzcdn.net/stream/a.mp3".to_string(),
        ),
        (
            "deezer",
            "https://audio-ssl.itunes.apple.com/itunes-assets/AudioPreview/a.m4a".to_string(),
        ),
        ("itunes", "https://evil.example/audio.m4a".to_string()),
        (
            "itunes",
            "https://audio-ssl.itunes.apple.com.evil.example/audio.m4a".to_string(),
        ),
        (
            "deezer",
            "https://cdns-preview-d.dzcdn.net/stream/a\nb.mp3".to_string(),
        ),
        (
            "deezer",
            format!("https://cdns-preview-d.dzcdn.net/{}", "a".repeat(2048)),
        ),
    ];
    for (provider, url) in invalid {
        assert_invalid(service.fetch_preview(provider, &url).await);
    }
}

#[tokio::test]
async fn fetch_preview_rejects_unknown_provider() {
    let dir = tempdir().expect("tempdir");
    let (service, _http) = service(&dir);
    let url = "https://cdns-preview-d.dzcdn.net/stream/a.mp3";
    assert_invalid(service.fetch_preview("missing", url).await);
    assert_invalid(service.fetch_preview("musicbrainz", url).await);
}
