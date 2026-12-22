mod common;

use common::{RouterServer, json_fixture, test_http};
use crateseek_metadata::{
    DeezerProvider, ItunesProvider, MetadataError, MetadataProvider, MetadataService,
    MusicBrainzProvider,
};
use std::sync::Arc;
use tempfile::tempdir;

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, MetadataError>) {
    assert!(matches!(result, Err(MetadataError::InvalidInput(_))));
}

#[tokio::test]
async fn follow_service_validates_providers_kinds_and_capabilities() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        (
            "/artist/27/albums?limit=50",
            json_fixture("deezer_artist_albums.json"),
        ),
        (
            "/ws/2/release?label=label-mbid&inc=artist-credits%2Blabels&fmt=json&limit=50",
            json_fixture("musicbrainz_browse_releases.json"),
        ),
    ])
    .await;
    let providers: Vec<Arc<dyn MetadataProvider>> = vec![
        Arc::new(DeezerProvider::with_base_url(
            Arc::clone(&http),
            server.url(""),
        )),
        Arc::new(ItunesProvider::with_base_url(
            Arc::clone(&http),
            server.url(""),
        )),
        Arc::new(MusicBrainzProvider::with_base_url(
            Arc::clone(&http),
            server.url(""),
        )),
    ];
    let service = MetadataService::with_providers(providers, Arc::clone(&http));
    assert!(service.supports_follow("artist", "deezer"));
    assert!(service.supports_follow("artist", "itunes"));
    assert!(service.supports_follow("artist", "musicbrainz"));
    assert!(service.supports_follow("label", "musicbrainz"));
    assert!(!service.supports_follow("label", "deezer"));
    assert!(!service.supports_follow("label", "itunes"));
    assert!(!service.supports_follow("artist", "feeds"));
    assert!(!service.supports_follow("bogus", "musicbrainz"));

    let releases = service
        .releases_for_follow("artist", "deezer", "27")
        .await
        .expect("deezer artist");
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].id, "6101");
    let label_releases = service
        .releases_for_follow("label", "musicbrainz", "label-mbid")
        .await
        .expect("label");
    assert_eq!(label_releases.len(), 1);
    assert_eq!(label_releases[0].id, "rel-browse-1");

    assert_invalid(service.releases_for_follow("label", "deezer", "27").await);
    assert_invalid(service.releases_for_follow("label", "itunes", "27").await);
    assert_invalid(service.releases_for_follow("bogus", "deezer", "27").await);
    assert_invalid(service.releases_for_follow("artist", "missing", "27").await);
    assert_invalid(service.releases_for_follow("artist", "deezer", "").await);
    assert_eq!(server.request_count(), 2);
    server.shutdown().await;
}
