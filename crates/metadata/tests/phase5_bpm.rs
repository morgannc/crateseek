mod common;

use async_trait::async_trait;
use common::{Response, RouterServer, json_fixture, test_http};
use crateseek_metadata::{
    CoverArtProvider, DeezerProvider, FeedsProvider, HttpClient, ItunesProvider, MetadataError,
    MetadataProvider, MetadataService, MusicBrainzProvider, ProviderCapabilities,
};
use std::sync::Arc;
use tempfile::tempdir;

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, MetadataError>) {
    assert!(matches!(result, Err(MetadataError::InvalidInput(_))));
}

struct FakeBpmProvider {
    id: &'static str,
    bpm: Option<f64>,
}

#[async_trait]
impl MetadataProvider for FakeBpmProvider {
    fn id(&self) -> &'static str {
        self.id
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            bpm: true,
            ..Default::default()
        }
    }

    async fn track_bpm(&self, track_id: &str) -> Result<Option<f64>, MetadataError> {
        if track_id == "missing" {
            Ok(None)
        } else {
            Ok(self.bpm)
        }
    }
}

struct NoBpmProvider;

#[async_trait]
impl MetadataProvider for NoBpmProvider {
    fn id(&self) -> &'static str {
        "itunes"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::default()
    }
}

fn service_with(
    providers: Vec<Arc<dyn MetadataProvider>>,
    http: Arc<HttpClient>,
) -> MetadataService {
    MetadataService::with_providers(providers, http)
}

#[tokio::test]
async fn deezer_track_bpm_parses_number_and_handles_missing_or_invalid() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/track/3135556", json_fixture("deezer_track.json")),
        (
            "/track/no-bpm",
            Response::json(r#"{"id":2,"title":"No BPM"}"#),
        ),
        ("/track/zero", Response::json(r#"{"id":3,"bpm":0}"#)),
        ("/track/integer", Response::json(r#"{"id":4,"bpm":128}"#)),
    ])
    .await;
    let provider = DeezerProvider::with_base_url(Arc::clone(&http), server.url(""));
    assert!(provider.capabilities().bpm);
    assert_eq!(
        provider.track_bpm("3135556").await.expect("bpm"),
        Some(123.5)
    );
    assert_eq!(provider.track_bpm("no-bpm").await.expect("missing"), None);
    assert_eq!(provider.track_bpm("zero").await.expect("zero"), None);
    assert_eq!(
        provider.track_bpm("integer").await.expect("integer"),
        Some(128.0)
    );
    assert_eq!(
        server.request_targets(),
        [
            "/track/3135556",
            "/track/no-bpm",
            "/track/zero",
            "/track/integer"
        ]
    );
    server.shutdown().await;
}

#[tokio::test]
async fn provider_bpm_services_validates_and_resolves_capability() {
    let dir = tempdir().expect("tempdir");
    let provider = Arc::new(FakeBpmProvider {
        id: "deezer",
        bpm: Some(127.5),
    });
    let service = service_with(vec![provider], test_http(&dir));
    assert_eq!(
        service
            .provider_bpm("deezer", "3135556")
            .await
            .expect("bpm"),
        Some(127.5)
    );
    assert_eq!(
        service
            .provider_bpm("deezer", "missing")
            .await
            .expect("none"),
        None
    );
    assert_invalid(service.provider_bpm("", "track").await);
    assert_invalid(service.provider_bpm("deezer", "").await);
    assert_invalid(service.provider_bpm("deezer", "   ").await);
    assert_invalid(service.provider_bpm("deezer", "bad\nid").await);
    assert_invalid(service.provider_bpm("deezer", &"x".repeat(513)).await);
    assert_invalid(service.provider_bpm("unknown", "track").await);

    let no_bpm = service_with(vec![Arc::new(NoBpmProvider)], test_http(&dir));
    assert_invalid(no_bpm.provider_bpm("itunes", "track").await);
}

#[tokio::test]
async fn non_deezer_providers_declare_no_bpm_and_default_unsupported() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let providers: Vec<Arc<dyn MetadataProvider>> = vec![
        Arc::new(ItunesProvider::new(Arc::clone(&http))),
        Arc::new(MusicBrainzProvider::new(Arc::clone(&http))),
        Arc::new(CoverArtProvider::new(Arc::clone(&http))),
        Arc::new(FeedsProvider::new(Arc::clone(&http), Vec::new())),
    ];
    for provider in providers {
        assert!(!provider.capabilities().bpm, "provider {}", provider.id());
        let error = provider
            .track_bpm("track-1")
            .await
            .expect_err("unsupported");
        assert!(matches!(
            error,
            MetadataError::Unsupported {
                provider: id,
                capability: "track_bpm",
            } if id == provider.id()
        ));
    }
}
