mod common;

use common::{RouterServer, json_fixture, sample_query, test_http, xml_fixture};
use crateseek_metadata::{
    CoverArtProvider, CoverRef, DeezerProvider, FeedsProvider, ItunesProvider, MetadataError,
    MetadataProvider, MusicBrainzProvider,
};
use std::sync::Arc;
use tempfile::tempdir;

fn ends_with(value: Option<&str>, suffix: &str) -> bool {
    value.is_some_and(|text| text.ends_with(suffix))
}

fn cover_ref(provider: &str, release_id: &str) -> Option<CoverRef> {
    Some(CoverRef {
        provider: provider.into(),
        release_id: release_id.into(),
    })
}

#[tokio::test]
async fn deezer_search_cover_preview_genres_and_releases() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/search/track", json_fixture("deezer_search_track.json")),
        ("/album/302127", json_fixture("deezer_album.json")),
        ("/track/3135556", json_fixture("deezer_track.json")),
        ("/editorial/0/charts", json_fixture("deezer_charts.json")),
        ("/search/album", json_fixture("deezer_search_album.json")),
    ])
    .await;
    let provider = DeezerProvider::with_base_url(Arc::clone(&http), server.url(""));
    let q = sample_query();
    assert_eq!(provider.id(), "deezer");
    assert!(provider.capabilities().bpm);
    let results = provider.search_track(&q).await.expect("search");
    assert_eq!(results.len(), 1);
    let c = &results[0];
    assert_eq!(c.provider, "deezer");
    assert_eq!(c.track_id, "3135556");
    assert_eq!(c.title, "One More Time");
    assert_eq!(c.artist, "Daft Punk");
    assert_eq!(c.album.as_deref(), Some("Discovery"));
    assert_eq!(c.duration_secs, Some(320));
    assert_eq!(c.isrc.as_deref(), Some("GBDUW0000059"));
    assert!(ends_with(c.preview_url.as_deref(), "/example.mp3"));
    assert!(ends_with(c.store_url.as_deref(), "/track/3135556"));
    provider.search_track(&q).await.expect("cached search");
    let cover = provider
        .cover("302127")
        .await
        .expect("cover")
        .expect("cover");
    assert_eq!(cover.url, "https://api.deezer.com/album/302127/cover_xl");
    assert_eq!((cover.width, cover.height), (None, None));
    let preview = provider.preview_url("3135556").await.expect("preview");
    assert!(
        preview
            .as_deref()
            .is_some_and(|u| u.ends_with("/stream/example.mp3"))
    );
    let bpm = provider.track_bpm("3135556").await.expect("bpm");
    assert_eq!(bpm, Some(123.5));
    let genres = provider.genres(&q).await.expect("genres");
    assert_eq!(genres, ["Electronic", "Dance"]);
    provider.genres(&q).await.expect("cached genres");
    let releases = provider.new_releases(5).await.expect("new releases");
    assert_eq!(releases.len(), 1);
    let r = &releases[0];
    assert_eq!(r.id, "5001");
    assert_eq!(r.title, "Random Access Memories");
    assert_eq!(r.artist, "Daft Punk");
    assert_eq!(r.release_date.as_deref(), Some("2013-05-17"));
    assert_eq!(r.source, "deezer");
    assert_eq!(r.cover, cover_ref("deezer", "5001"));
    assert!(ends_with(r.store_url.as_deref(), "/album/5001"));
    assert_eq!(r.search_query, "daft punk random access memories");
    let artist_releases = provider.artist_releases("Daft Punk").await.expect("artist");
    assert_eq!(artist_releases.len(), 1);
    assert_eq!(artist_releases[0].id, "6001");
    assert_eq!(artist_releases[0].search_query, "daft punk homework");
    assert_eq!(
        server.request_targets(),
        [
            "/search/track?q=Daft%20Punk%20One%20More%20Time&limit=10",
            "/album/302127",
            "/track/3135556",
            "/search/track?q=Daft%20Punk%20One%20More%20Time&limit=1",
            "/editorial/0/charts",
            "/search/album?q=artist%3A%22Daft%20Punk%22&limit=50",
        ]
    );
    assert_eq!(server.request_count(), 6);
    let empty_server = RouterServer::start(vec![(
        "/editorial/0/charts",
        json_fixture("deezer_charts_empty.json"),
    )])
    .await;
    let empty = DeezerProvider::with_base_url(Arc::clone(&http), empty_server.url(""));
    assert!(empty.new_releases(5).await.expect("empty").is_empty());
    server.shutdown().await;
    empty_server.shutdown().await;
}

#[tokio::test]
async fn itunes_search_cover_preview_genres_and_releases() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        (
            "/search?term=Daft%20Punk%20One%20More%20Time&entity=song&limit=10",
            json_fixture("itunes_search_song.json"),
        ),
        ("/lookup?id=1440833098", json_fixture("itunes_lookup.json")),
        ("/lookup?id=plain", json_fixture("itunes_lookup_plain.json")),
        ("/lookup?id=1440833099", json_fixture("itunes_lookup.json")),
        (
            "/search?term=Daft%20Punk%20One%20More%20Time&entity=song&limit=1",
            json_fixture("itunes_search_song.json"),
        ),
        (
            "/search?term=Daft%20Punk&entity=album&limit=50",
            json_fixture("itunes_search_album.json"),
        ),
    ])
    .await;
    let provider = ItunesProvider::with_base_url(Arc::clone(&http), server.url(""));
    let q = sample_query();
    assert_eq!(provider.id(), "itunes");
    let results = provider.search_track(&q).await.expect("search");
    assert_eq!(results.len(), 1);
    let c = &results[0];
    assert_eq!(c.provider, "itunes");
    assert_eq!(c.track_id, "1440833099");
    assert_eq!(c.title, "One More Time");
    assert_eq!(c.artist, "Daft Punk");
    assert_eq!(c.album.as_deref(), Some("Discovery"));
    assert_eq!(c.duration_secs, Some(320));
    assert_eq!(c.isrc, None);
    assert!(ends_with(c.preview_url.as_deref(), "/example.m4a"));
    assert!(ends_with(
        c.store_url.as_deref(),
        "/one-more-time/1440833098?i=1440833099"
    ));
    provider.search_track(&q).await.expect("cached search");
    let cover = provider
        .cover("1440833098")
        .await
        .expect("cover")
        .expect("cover");
    assert_eq!(
        cover.url,
        "https://is1-ssl.mzstatic.com/image/thumb/example/600x600bb.jpg"
    );
    let plain = provider
        .cover("plain")
        .await
        .expect("plain cover")
        .expect("plain");
    assert_eq!(
        plain.url,
        "https://is1-ssl.mzstatic.com/image/thumb/example/600x600.jpg"
    );
    provider.cover("1440833098").await.expect("cached cover");
    let preview = provider.preview_url("1440833099").await.expect("preview");
    assert!(
        preview
            .as_deref()
            .is_some_and(|u| u.ends_with("/example.m4a"))
    );
    assert_eq!(provider.genres(&q).await.expect("genres"), ["Electronic"]);
    let releases = provider.artist_releases("Daft Punk").await.expect("artist");
    assert_eq!(releases.len(), 1);
    let r = &releases[0];
    assert_eq!(r.id, "7001");
    assert_eq!(r.title, "Homework");
    assert_eq!(r.artist, "Daft Punk");
    assert_eq!(r.release_date.as_deref(), Some("1997-01-20"));
    assert_eq!(r.genre.as_deref(), Some("Electronic"));
    assert_eq!(r.source, "itunes");
    assert_eq!(r.cover, cover_ref("itunes", "7001"));
    assert!(ends_with(r.store_url.as_deref(), "/album/homework/7001"));
    assert_eq!(r.search_query, "daft punk homework");
    provider
        .artist_releases("Daft Punk")
        .await
        .expect("cached artist");
    assert_eq!(
        server.request_targets(),
        [
            "/search?term=Daft%20Punk%20One%20More%20Time&entity=song&limit=10",
            "/lookup?id=1440833098",
            "/lookup?id=plain",
            "/lookup?id=1440833099",
            "/search?term=Daft%20Punk%20One%20More%20Time&entity=song&limit=1",
            "/search?term=Daft%20Punk&entity=album&limit=50",
        ]
    );
    assert_eq!(server.request_count(), 6);
    server.shutdown().await;
}

#[tokio::test]
async fn musicbrainz_search_genres_and_releases() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        (
            "/ws/2/recording",
            json_fixture("musicbrainz_search_recording.json"),
        ),
        (
            "/ws/2/recording/rec-1",
            json_fixture("musicbrainz_recording_genres.json"),
        ),
        ("/ws/2/release", json_fixture("musicbrainz_releases.json")),
    ])
    .await;
    let provider = MusicBrainzProvider::with_base_url(Arc::clone(&http), server.url(""));
    let q = sample_query();
    assert_eq!(provider.id(), "musicbrainz");
    let results = provider.search_track(&q).await.expect("search");
    assert_eq!(results.len(), 1);
    let c = &results[0];
    assert_eq!(c.provider, "musicbrainz");
    assert_eq!(c.track_id, "rec-1");
    assert_eq!(c.title, "One More Time");
    assert_eq!(c.artist, "Daft Punk");
    assert_eq!(c.album.as_deref(), Some("Discovery"));
    assert_eq!(c.duration_secs, Some(320));
    assert_eq!(c.isrc.as_deref(), Some("GBDUW0000059"));
    assert_eq!(c.preview_url, None);
    assert!(ends_with(c.store_url.as_deref(), "/recording/rec-1"));
    provider.search_track(&q).await.expect("cached search");
    assert_eq!(
        provider.genres(&q).await.expect("genres"),
        ["electronic", "house"]
    );
    provider.genres(&q).await.expect("cached genres");
    let releases = provider.new_releases(5).await.expect("new releases");
    assert_eq!(releases.len(), 2);
    let r = &releases[0];
    assert_eq!(r.id, "rel-1");
    assert_eq!(r.title, "Discovery");
    assert_eq!(r.artist, "Daft Punk");
    assert_eq!(r.label.as_deref(), Some("Virgin"));
    assert_eq!(r.release_date.as_deref(), Some("2001-03-12"));
    assert_eq!(r.source, "musicbrainz");
    assert_eq!(r.cover, cover_ref("coverart", "rel-1"));
    assert!(ends_with(r.store_url.as_deref(), "/release/rel-1"));
    assert_eq!(r.search_query, "daft punk discovery");
    let artist_releases = provider.artist_releases("Daft Punk").await.expect("artist");
    assert_eq!(artist_releases.len(), 2);
    assert_eq!(
        server.request_targets(),
        [
            "/ws/2/recording?query=Daft%20Punk%20One%20More%20Time&fmt=json&limit=10",
            "/ws/2/recording?query=Daft%20Punk%20One%20More%20Time&fmt=json&limit=1",
            "/ws/2/recording/rec-1?inc=genres&fmt=json",
            "/ws/2/release?query=date%3A%5Bnow-30days%20TO%20now%5D&fmt=json&limit=5",
            "/ws/2/release?query=artist%3A%22Daft%20Punk%22&fmt=json&limit=50",
        ]
    );
    assert_eq!(server.request_count(), 5);
    server.shutdown().await;
}

#[tokio::test]
async fn coverart_prefers_front_and_handles_fallbacks() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/release/rel-1", json_fixture("coverart_release.json")),
        (
            "/release/fallback",
            json_fixture("coverart_release_fallback.json"),
        ),
        ("/release/empty", json_fixture("coverart_empty.json")),
    ])
    .await;
    let provider = CoverArtProvider::with_base_url(Arc::clone(&http), server.url(""));
    assert_eq!(provider.id(), "coverart");
    let cover = provider
        .cover("rel-1")
        .await
        .expect("cover")
        .expect("front");
    assert_eq!(
        cover.url,
        "https://archive.org/download/example/front-500.jpg"
    );
    assert_eq!((cover.width, cover.height), (Some(1200), Some(1200)));
    let fallback = provider
        .cover("fallback")
        .await
        .expect("fallback")
        .expect("large");
    assert_eq!(
        fallback.url,
        "https://archive.org/download/example/front-large.jpg"
    );
    assert_eq!((fallback.width, fallback.height), (None, None));
    assert_eq!(provider.cover("empty").await.expect("empty"), None);
    provider.cover("rel-1").await.expect("cached cover");
    assert_eq!(server.request_count(), 3);
    assert_eq!(
        server.request_targets(),
        ["/release/rel-1", "/release/fallback", "/release/empty"]
    );
    server.shutdown().await;
}

#[tokio::test]
async fn feeds_parse_rss_items_and_cache() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![("/feed.xml", xml_fixture("feeds_rss.xml"))]).await;
    let provider = FeedsProvider::new(Arc::clone(&http), vec![server.url("/feed.xml")]);
    assert_eq!(provider.id(), "feeds");
    let releases = provider.new_releases(10).await.expect("rss");
    assert_eq!(releases.len(), 3);
    let first = &releases[0];
    assert_eq!(first.id, "rss-item-1");
    assert_eq!(first.title, "One More Time");
    assert_eq!(first.artist, "Daft Punk");
    assert_eq!(first.release_date.as_deref(), Some("2024-05-19"));
    assert_eq!(first.genre.as_deref(), Some("Electronic"));
    assert_eq!(first.source, "feeds");
    assert_eq!(first.cover, None);
    assert!(
        first
            .store_url
            .as_deref()
            .is_some_and(|u| u.ends_with("/one-more-time"))
    );
    assert!(
        first
            .preview_url
            .as_deref()
            .is_some_and(|u| u.ends_with(".mp3"))
    );
    assert_eq!(first.search_query, "daft punk one more time");
    assert_eq!(releases[1].artist, "Artist Two");
    assert_eq!(releases[1].release_date.as_deref(), Some("2024-06-01"));
    assert_eq!(releases[1].id, "https://example.com/releases/homework");
    assert_eq!(releases[2].artist, "Electronic Music News");
    assert_eq!(releases[2].release_date, None);
    provider.new_releases(10).await.expect("cached rss");
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn feeds_parse_atom_items_limit_and_malformed() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/atom.xml", xml_fixture("feeds_atom.xml")),
        ("/broken.xml", xml_fixture("feeds_malformed.xml")),
    ])
    .await;
    let provider = FeedsProvider::new(Arc::clone(&http), vec![server.url("/atom.xml")]);
    let releases = provider.new_releases(10).await.expect("atom");
    assert_eq!(releases.len(), 2);
    let first = &releases[0];
    assert_eq!(first.id, "urn:uuid:entry-1");
    assert_eq!(first.title, "Discovery");
    assert_eq!(first.artist, "Artist A");
    assert_eq!(first.release_date.as_deref(), Some("2024-05-20"));
    assert_eq!(first.genre.as_deref(), Some("House"));
    assert!(
        first
            .store_url
            .as_deref()
            .is_some_and(|u| u.ends_with("/discovery"))
    );
    assert!(
        first
            .preview_url
            .as_deref()
            .is_some_and(|u| u.ends_with(".mp3"))
    );
    assert_eq!(first.search_query, "artist a discovery");
    let second = &releases[1];
    assert_eq!(second.id, "https://example.com/atom/homework");
    assert_eq!(second.release_date.as_deref(), Some("2024-05-21"));
    assert_eq!(second.artist, "Label Feed");
    assert_eq!(second.genre.as_deref(), Some("Techno"));
    assert_eq!(second.search_query, "label feed homework");
    assert_eq!(provider.new_releases(1).await.expect("limited").len(), 1);
    assert_eq!(server.request_count(), 1);
    let broken = FeedsProvider::new(Arc::clone(&http), vec![server.url("/broken.xml")]);
    let error = broken.new_releases(10).await.expect_err("malformed xml");
    assert!(matches!(error, MetadataError::InvalidInput(_)));
    server.shutdown().await;
}
