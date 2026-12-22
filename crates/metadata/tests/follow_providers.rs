mod common;

use common::{RouterServer, json_fixture, test_http};
use crateseek_metadata::{
    CoverRef, DeezerProvider, ItunesProvider, MetadataError, MetadataProvider, MusicBrainzProvider,
};
use std::sync::Arc;
use tempfile::tempdir;

fn cover_ref(provider: &str, release_id: &str) -> Option<CoverRef> {
    Some(CoverRef {
        provider: provider.into(),
        release_id: release_id.into(),
    })
}

#[tokio::test]
async fn deezer_artist_by_id_and_label_unsupported() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![(
        "/artist/27/albums?limit=50",
        json_fixture("deezer_artist_albums.json"),
    )])
    .await;
    let provider = DeezerProvider::with_base_url(Arc::clone(&http), server.url(""));
    let caps = provider.capabilities();
    assert!(caps.artist_releases_by_id);
    assert!(!caps.label_releases);
    let releases = provider.artist_releases_by_id("27").await.expect("albums");
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].id, "6101");
    assert_eq!(releases[0].title, "Alive 2007");
    assert_eq!(releases[0].artist, "Daft Punk");
    assert_eq!(releases[0].release_date.as_deref(), Some("2007-11-19"));
    assert_eq!(releases[0].source, "deezer");
    assert_eq!(releases[0].cover, cover_ref("deezer", "6101"));
    assert_eq!(releases[0].search_query, "daft punk alive 2007");
    let error = provider
        .label_releases("27")
        .await
        .expect_err("label unsupported");
    assert!(matches!(
        error,
        MetadataError::Unsupported {
            provider: "deezer",
            capability: "label_releases"
        }
    ));
    assert_eq!(server.request_targets(), ["/artist/27/albums?limit=50"]);
    server.shutdown().await;
}

#[tokio::test]
async fn itunes_artist_by_id_and_label_unsupported() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![(
        "/lookup?id=27&entity=album",
        json_fixture("itunes_lookup_album.json"),
    )])
    .await;
    let provider = ItunesProvider::with_base_url(Arc::clone(&http), server.url(""));
    let caps = provider.capabilities();
    assert!(caps.artist_releases_by_id);
    assert!(!caps.label_releases);
    let releases = provider.artist_releases_by_id("27").await.expect("albums");
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0].id, "7101");
    assert_eq!(releases[0].title, "Alive 2007");
    assert_eq!(releases[0].artist, "Daft Punk");
    assert_eq!(releases[0].release_date.as_deref(), Some("2007-11-19"));
    assert_eq!(releases[0].genre.as_deref(), Some("Electronic"));
    assert_eq!(releases[0].source, "itunes");
    assert_eq!(releases[0].cover, cover_ref("itunes", "7101"));
    let error = provider
        .label_releases("27")
        .await
        .expect_err("label unsupported");
    assert!(matches!(
        error,
        MetadataError::Unsupported {
            provider: "itunes",
            capability: "label_releases"
        }
    ));
    assert_eq!(server.request_targets(), ["/lookup?id=27&entity=album"]);
    server.shutdown().await;
}

#[tokio::test]
async fn musicbrainz_artist_and_label_browse_by_mbid() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let artist_target =
        "/ws/2/release?artist=artist-mbid&inc=artist-credits%2Blabels&fmt=json&limit=50";
    let label_target =
        "/ws/2/release?label=label-mbid&inc=artist-credits%2Blabels&fmt=json&limit=50";
    let server = RouterServer::start(vec![
        (
            artist_target,
            json_fixture("musicbrainz_browse_releases.json"),
        ),
        (
            label_target,
            json_fixture("musicbrainz_browse_releases.json"),
        ),
    ])
    .await;
    let provider = MusicBrainzProvider::with_base_url(Arc::clone(&http), server.url(""));
    let caps = provider.capabilities();
    assert!(caps.artist_releases_by_id);
    assert!(caps.label_releases);
    let by_artist = provider
        .artist_releases_by_id("artist-mbid")
        .await
        .expect("artist");
    assert_eq!(by_artist.len(), 1);
    assert_eq!(by_artist[0].id, "rel-browse-1");
    assert_eq!(by_artist[0].artist, "Daft Punk");
    assert_eq!(by_artist[0].label.as_deref(), Some("Virgin"));
    assert_eq!(by_artist[0].source, "musicbrainz");
    assert_eq!(by_artist[0].cover, cover_ref("coverart", "rel-browse-1"));
    assert!(
        by_artist[0]
            .store_url
            .as_deref()
            .is_some_and(|url| url.ends_with("/release/rel-browse-1"))
    );
    let by_label = provider.label_releases("label-mbid").await.expect("label");
    assert_eq!(by_label.len(), 1);
    assert_eq!(by_label[0].id, "rel-browse-1");
    assert_eq!(server.request_targets(), [artist_target, label_target]);
    server.shutdown().await;
}
