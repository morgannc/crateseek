mod common;

use async_trait::async_trait;
use common::{
    Response, RouterServer, candidate, jpeg_bytes, png_bytes, release, test_http, xml_fixture,
};
use crateseek_metadata::{
    CoverArt, CoverImage, FeedsProvider, HttpClient, MetadataConfig, MetadataError,
    MetadataProvider, MetadataService, ProviderCapabilities, Release, TrackCandidate, TrackQuery,
};
use std::sync::{Arc, Mutex, RwLock};
use tempfile::tempdir;

struct FakeProvider {
    id: &'static str,
    caps: ProviderCapabilities,
    search: Vec<TrackCandidate>,
    news: Vec<Release>,
    genres: Vec<String>,
    cover: Option<CoverArt>,
    fail: bool,
    last_query: Mutex<Option<TrackQuery>>,
}

impl FakeProvider {
    fn new(id: &'static str, caps: ProviderCapabilities) -> Self {
        Self {
            id,
            caps,
            search: Vec::new(),
            news: Vec::new(),
            genres: Vec::new(),
            cover: None,
            fail: false,
            last_query: Mutex::new(None),
        }
    }

    fn result<T: Clone>(&self, value: &T) -> Result<T, MetadataError> {
        if self.fail {
            return Err(MetadataError::InvalidInput("fail".into()));
        }
        Ok(value.clone())
    }
}

#[async_trait]
impl MetadataProvider for FakeProvider {
    fn id(&self) -> &'static str {
        self.id
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.caps
    }

    async fn search_track(
        &self,
        _query: &TrackQuery,
    ) -> Result<Vec<TrackCandidate>, MetadataError> {
        self.result(&self.search)
    }

    async fn cover(&self, _release_id: &str) -> Result<Option<CoverArt>, MetadataError> {
        self.result(&self.cover)
    }

    async fn genres(&self, query: &TrackQuery) -> Result<Vec<String>, MetadataError> {
        *self.last_query.lock().expect("lock") = Some(query.clone());
        self.result(&self.genres)
    }

    async fn new_releases(&self, _limit: usize) -> Result<Vec<Release>, MetadataError> {
        self.result(&self.news)
    }
}

fn service_with(providers: Vec<Arc<FakeProvider>>, http: Arc<HttpClient>) -> MetadataService {
    let providers: Vec<Arc<dyn MetadataProvider>> = providers
        .into_iter()
        .map(|provider| provider as Arc<dyn MetadataProvider>)
        .collect();
    MetadataService::with_providers(providers, http)
}

fn assert_invalid<T: std::fmt::Debug>(result: Result<T, MetadataError>) {
    assert!(matches!(result, Err(MetadataError::InvalidInput(_))));
}

fn cover_provider(id: &'static str, url: &str) -> FakeProvider {
    FakeProvider {
        cover: Some(CoverArt {
            url: url.into(),
            ..Default::default()
        }),
        ..FakeProvider::new(
            id,
            ProviderCapabilities {
                cover: true,
                ..Default::default()
            },
        )
    }
}

fn failing(id: &'static str, caps: ProviderCapabilities) -> FakeProvider {
    FakeProvider {
        fail: true,
        ..FakeProvider::new(id, caps)
    }
}

async fn fetch_ok(service: &MetadataService, provider: &str, id: &str) -> CoverImage {
    service
        .fetch_cover_image(provider, id)
        .await
        .expect("cover")
}

#[test]
fn new_service_has_taxonomy_and_accepts_config() {
    let dir = tempdir().expect("tempdir");
    let config = MetadataConfig {
        cache_dir: dir.path().join("cache"),
        feed_urls: vec![],
    };
    let service = MetadataService::new(config).expect("service");
    let taxonomy = service.taxonomy();
    assert_eq!(taxonomy.len(), 24);
    assert!(taxonomy.iter().any(|genre| genre.id == "unknown"));
}

#[tokio::test]
async fn news_merges_dedupes_sorts_and_maps_genre() {
    let dir = tempdir().expect("tempdir");
    let caps = ProviderCapabilities {
        new_releases: true,
        ..Default::default()
    };
    let mut first = FakeProvider::new("deezer", caps);
    first.news = vec![
        release(
            "a1",
            "One More Time",
            "Daft Punk",
            Some("2026-01-02"),
            Some("Techno"),
        ),
        release("a2", "No Date", "Artist", None, Some("nonsense")),
        release("a3", "", "Artist", Some("2026-01-01"), None),
        release(
            "a4",
            "Old Song",
            "Artist",
            Some("2025-01-01"),
            Some("House"),
        ),
    ];
    let mut second = FakeProvider::new("feeds", caps);
    second.news = vec![
        release(
            "b1",
            "one more time",
            "daft punk",
            Some("2026-06-01"),
            Some("Pop"),
        ),
        release("b2", "Newest", "Other", Some("2026-03-01"), Some("Jazz")),
    ];
    let service = service_with(vec![Arc::new(first), Arc::new(second)], test_http(&dir));
    let news = service.news().await;
    let ids: Vec<&str> = news.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, ["b2", "a1", "a4", "a2"]);
    assert_eq!(news[1].source, "test");
    assert_eq!(news[1].genre.as_deref(), Some("techno"));
    assert_eq!(news[1].search_query, "daft punk one more time");
    assert_eq!(news[2].genre.as_deref(), Some("house"));
    assert_eq!(news[3].genre, None);
}

#[tokio::test]
async fn news_falls_back_tolerates_errors_and_handles_all_failing() {
    let dir = tempdir().expect("tempdir");
    let caps = ProviderCapabilities {
        new_releases: true,
        ..Default::default()
    };
    let empty_deezer = FakeProvider::new("deezer", caps);
    let mut mb = FakeProvider::new("musicbrainz", caps);
    mb.news = vec![release(
        "m1",
        "Mb Release",
        "Mb Artist",
        Some("2026-01-01"),
        None,
    )];
    let broken_feeds = failing("feeds", caps);
    let service = service_with(
        vec![Arc::new(empty_deezer), Arc::new(mb), Arc::new(broken_feeds)],
        test_http(&dir),
    );
    let news = service.news().await;
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].id, "m1");
    let broken = failing("deezer", caps);
    let service = service_with(vec![Arc::new(broken)], test_http(&dir));
    assert!(service.news().await.is_empty());
}

#[tokio::test]
async fn news_caps_at_one_hundred() {
    let dir = tempdir().expect("tempdir");
    let mut provider = FakeProvider::new(
        "deezer",
        ProviderCapabilities {
            new_releases: true,
            ..Default::default()
        },
    );
    provider.news = (0..150)
        .map(|index| {
            let date = format!("2026-01-{:02}", index % 28 + 1);
            release(
                &format!("r{index}"),
                &format!("Title {index}"),
                "Artist",
                Some(&date),
                None,
            )
        })
        .collect();
    let service = service_with(vec![Arc::new(provider)], test_http(&dir));
    assert_eq!(service.news().await.len(), 100);
}

#[tokio::test]
async fn resolve_genre_order_fallback_unknown_and_filename() {
    let dir = tempdir().expect("tempdir");
    let genre_caps = ProviderCapabilities {
        genres: true,
        ..Default::default()
    };
    let unknown = FakeProvider {
        genres: vec!["nonsense".into()],
        ..FakeProvider::new("deezer", genre_caps)
    };
    let known = Arc::new(FakeProvider {
        genres: vec!["House".into(), "Deep House".into()],
        ..FakeProvider::new("itunes", genre_caps)
    });
    let service = service_with(vec![Arc::new(unknown), Arc::clone(&known)], test_http(&dir));
    assert_eq!(service.resolve_genre(&TrackQuery::default()).await, "house");
    let broken = failing("deezer", genre_caps);
    let empty = FakeProvider::new("itunes", genre_caps);
    let service = service_with(vec![Arc::new(broken), Arc::new(empty)], test_http(&dir));
    assert_eq!(
        service.resolve_genre(&TrackQuery::default()).await,
        "unknown"
    );
    let service = service_with(vec![Arc::clone(&known)], test_http(&dir));
    let genre = service
        .resolve_genre_for_filename("/music/01 - Daft Punk - One More Time.mp3")
        .await;
    assert_eq!(genre, "house");
    let query = known
        .last_query
        .lock()
        .expect("lock")
        .clone()
        .expect("query");
    assert_eq!(query.artist.as_deref(), Some("Daft Punk"));
    assert_eq!(query.title, "One More Time");
    assert_eq!(service.resolve_genre_for_filename("").await, "unknown");
}

#[tokio::test]
async fn match_track_isrc_fuzzy_and_error_tolerance() {
    let dir = tempdir().expect("tempdir");
    let caps = ProviderCapabilities {
        search_track: true,
        ..Default::default()
    };
    let broken = failing("deezer", caps);
    let mut provider = FakeProvider::new("itunes", caps);
    provider.search = vec![
        candidate("t1", "One More Time", "Daft Punk", Some("GBDUW0000059")),
        candidate("t2", "Something Else", "Other", None),
    ];
    let service = service_with(vec![Arc::new(broken), Arc::new(provider)], test_http(&dir));
    let by_isrc = service
        .match_track(&TrackQuery {
            artist: Some("Daft Punk".into()),
            title: "One More Time".into(),
            duration_secs: Some(320),
            isrc: Some("GBDUW0000059".into()),
            ..Default::default()
        })
        .await
        .expect("match");
    assert!(by_isrc.matched_by_isrc);
    assert_eq!(by_isrc.candidate.track_id, "t1");
    let fuzzy = service
        .match_track(&TrackQuery {
            artist: Some("daft punk".into()),
            title: "one more time".into(),
            duration_secs: Some(321),
            ..Default::default()
        })
        .await
        .expect("fuzzy");
    assert_eq!(fuzzy.candidate.track_id, "t1");
    assert!(fuzzy.score > 0.7);
}

#[tokio::test]
async fn cover_fetches_jpeg_png_and_uses_disk_cache() {
    let dir = tempdir().expect("tempdir");
    let server = RouterServer::start(vec![
        ("/jpg", Response::bytes(&jpeg_bytes())),
        ("/png", Response::bytes(&png_bytes())),
    ])
    .await;
    let jpg = cover_provider("coverart", &server.url("/jpg"));
    let png = cover_provider("deezer", &server.url("/png"));
    let service = service_with(vec![Arc::new(jpg), Arc::new(png)], test_http(&dir));
    let image = fetch_ok(&service, "coverart", "r1").await;
    assert_eq!(image.mime, "image/jpeg");
    assert_eq!(image.bytes, jpeg_bytes());
    fetch_ok(&service, "coverart", "r1").await;
    assert_eq!(fetch_ok(&service, "deezer", "r2").await.mime, "image/png");
    assert_eq!(server.request_count(), 2);
    server.shutdown().await;
}

#[tokio::test]
async fn cover_rejects_invalid_inputs_url_format_and_magic() {
    let dir = tempdir().expect("tempdir");
    let server = RouterServer::start(vec![("/bad", Response::bytes(b"not an image"))]).await;
    let provider = cover_provider("coverart", "ftp://example.com/image.jpg");
    let service = service_with(vec![Arc::new(provider)], test_http(&dir));
    assert_invalid(service.fetch_cover_image("coverart", "1").await);
    let overlong = "x".repeat(513);
    assert_invalid(service.fetch_cover_image("coverart", &overlong).await);
    assert_invalid(service.fetch_cover_image("missing", "1").await);
    let bad_magic = cover_provider("coverart", &server.url("/bad"));
    let service = service_with(vec![Arc::new(bad_magic)], test_http(&dir));
    assert_invalid(service.fetch_cover_image("coverart", "1").await);
    let missing = FakeProvider::new(
        "coverart",
        ProviderCapabilities {
            cover: true,
            ..Default::default()
        },
    );
    let service = service_with(vec![Arc::new(missing)], test_http(&dir));
    let result = service.fetch_cover_image("coverart", "1").await;
    assert!(
        result
            .expect_err("missing")
            .to_string()
            .contains("cover not found")
    );
    server.shutdown().await;
}

#[tokio::test]
async fn set_feed_urls_updates_news_results() {
    let dir = tempdir().expect("tempdir");
    let http = test_http(&dir);
    let server = RouterServer::start(vec![
        ("/first.xml", xml_fixture("feeds_atom.xml")),
        ("/second.xml", xml_fixture("feeds_rss.xml")),
    ])
    .await;
    let shared = Arc::new(RwLock::new(vec![server.url("/first.xml")]));
    let provider = FeedsProvider::with_shared_urls(Arc::clone(&http), Arc::clone(&shared));
    let service =
        MetadataService::with_providers_and_feed_urls(vec![Arc::new(provider)], http, shared);
    let first = service.news().await;
    assert!(first.iter().any(|item| item.id == "urn:uuid:entry-1"));
    assert!(first.iter().all(|item| item.id != "rss-item-1"));
    service.set_feed_urls(vec![server.url("/second.xml")]);
    let second = service.news().await;
    assert!(second.iter().any(|item| item.id == "rss-item-1"));
    assert!(second.iter().all(|item| item.id != "urn:uuid:entry-1"));
    server.shutdown().await;
}
