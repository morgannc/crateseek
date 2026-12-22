mod common;

use common::{RouterServer, fixture, json_fixture, sample_query, test_http, xml_fixture};
use crateseek_metadata::{
    CacheKind, DeezerProvider, FeedsProvider, MetadataProvider, MusicBrainzProvider,
};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tempfile::tempdir;

fn hours_ago(hours: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(hours * 60 * 60)
}

#[tokio::test]
async fn deezer_news_expires_after_news_ttl_and_metadata_stays_cached() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/editorial/0/charts", json_fixture("deezer_charts.json")),
        ("/search/track", json_fixture("deezer_search_track.json")),
        ("/search/album", json_fixture("deezer_search_album.json")),
    ])
    .await;
    let base = server.url("");
    let provider = DeezerProvider::with_base_url(Arc::clone(&http), base.clone());

    let charts_url = format!("{base}/editorial/0/charts");
    http.cache()
        .write_with_now(
            CacheKind::News,
            "deezer",
            &charts_url,
            fixture("deezer_charts.json").as_bytes(),
            hours_ago(7),
        )
        .expect("seed news");
    let releases = provider.new_releases(5).await.expect("new releases");
    assert_eq!(releases.len(), 1);
    assert_eq!(server.request_count(), 1);

    let metadata_time = hours_ago(29 * 24);
    let search_url = server.url("/search/track?q=Daft%20Punk%20One%20More%20Time&limit=10");
    http.cache()
        .write_with_now(
            CacheKind::Metadata,
            "deezer",
            &search_url,
            fixture("deezer_search_track.json").as_bytes(),
            metadata_time,
        )
        .expect("seed search");
    let results = provider
        .search_track(&sample_query())
        .await
        .expect("search");
    assert_eq!(results.len(), 1);
    assert_eq!(server.request_count(), 1);

    let artist_url = server.url("/search/album?q=artist%3A%22Daft%20Punk%22&limit=50");
    http.cache()
        .write_with_now(
            CacheKind::Metadata,
            "deezer",
            &artist_url,
            fixture("deezer_search_album.json").as_bytes(),
            metadata_time,
        )
        .expect("seed artist");
    let artist_releases = provider.artist_releases("Daft Punk").await.expect("artist");
    assert_eq!(artist_releases.len(), 1);
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn musicbrainz_news_expires_after_news_ttl_and_metadata_stays_cached() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        (
            "/ws/2/recording",
            json_fixture("musicbrainz_search_recording.json"),
        ),
        ("/ws/2/release", json_fixture("musicbrainz_releases.json")),
    ])
    .await;
    let base = server.url("");
    let provider = MusicBrainzProvider::with_base_url(Arc::clone(&http), base.clone());

    let news_url =
        server.url("/ws/2/release?query=date%3A%5Bnow-30days%20TO%20now%5D&fmt=json&limit=5");
    http.cache()
        .write_with_now(
            CacheKind::News,
            "musicbrainz",
            &news_url,
            fixture("musicbrainz_releases.json").as_bytes(),
            hours_ago(7),
        )
        .expect("seed news");
    let releases = provider.new_releases(5).await.expect("new releases");
    assert_eq!(releases.len(), 2);
    assert_eq!(server.request_count(), 1);

    let metadata_time = hours_ago(29 * 24);
    let search_url =
        server.url("/ws/2/recording?query=Daft%20Punk%20One%20More%20Time&fmt=json&limit=10");
    http.cache()
        .write_with_now(
            CacheKind::Metadata,
            "musicbrainz",
            &search_url,
            fixture("musicbrainz_search_recording.json").as_bytes(),
            metadata_time,
        )
        .expect("seed search");
    let results = provider
        .search_track(&sample_query())
        .await
        .expect("search");
    assert_eq!(results.len(), 1);
    assert_eq!(server.request_count(), 1);

    let artist_url = server.url("/ws/2/release?query=artist%3A%22Daft%20Punk%22&fmt=json&limit=50");
    http.cache()
        .write_with_now(
            CacheKind::Metadata,
            "musicbrainz",
            &artist_url,
            fixture("musicbrainz_releases.json").as_bytes(),
            metadata_time,
        )
        .expect("seed artist");
    let artist_releases = provider.artist_releases("Daft Punk").await.expect("artist");
    assert_eq!(artist_releases.len(), 2);
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn feeds_news_expires_after_news_ttl() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![("/feed.xml", xml_fixture("feeds_rss.xml"))]).await;
    let feed_url = server.url("/feed.xml");
    http.cache()
        .write_with_now(
            CacheKind::News,
            "feeds",
            &feed_url,
            fixture("feeds_rss.xml").as_bytes(),
            hours_ago(7),
        )
        .expect("seed feed");
    let provider = FeedsProvider::new(Arc::clone(&http), vec![feed_url]);
    let releases = provider.new_releases(10).await.expect("rss");
    assert_eq!(releases.len(), 3);
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}
