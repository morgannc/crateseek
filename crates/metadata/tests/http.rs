mod common;

use common::{Response, TestServer};
use crateseek_metadata::{CacheKind, DiskCache, HttpClient, MetadataError, USER_AGENT};
use std::time::{Duration, SystemTime};
use tempfile::tempdir;

fn client(cache: &DiskCache, timeout_ms: u64, interval_ms: u64) -> HttpClient {
    HttpClient::with_options(
        cache.clone(),
        Duration::from_millis(timeout_ms),
        Duration::from_millis(interval_ms),
    )
    .expect("client")
}

#[tokio::test]
async fn sends_user_agent_and_caches_json() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::json(r#"{"name":"hello"}"#)).await;
    let http = client(&cache, 2000, 0);
    let url = server.url("/json");

    let value: serde_json::Value = http
        .get_json("prov", &url, CacheKind::Metadata)
        .await
        .expect("json");
    assert_eq!(value["name"], "hello");
    assert_eq!(server.request_count(), 1);
    let agents = server.user_agents();
    assert_eq!(agents, vec![USER_AGENT.to_string()]);

    let again: serde_json::Value = http
        .get_json("prov", &url, CacheKind::Metadata)
        .await
        .expect("cached json");
    assert_eq!(again["name"], "hello");
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn caches_bytes_and_avoids_second_request() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::bytes(b"cover-bytes")).await;
    let http = client(&cache, 2000, 0);
    let url = server.url("/cover.jpg");

    let first = http
        .get_bytes("cover", &url, CacheKind::Cover)
        .await
        .expect("bytes");
    let second = http
        .get_bytes("cover", &url, CacheKind::Cover)
        .await
        .expect("cached bytes");
    assert_eq!(first, b"cover-bytes");
    assert_eq!(second, b"cover-bytes");
    assert_eq!(server.request_count(), 1);
    assert_eq!(
        cache.read_fresh(CacheKind::Cover, "cover", &url),
        Some(b"cover-bytes".to_vec())
    );
    server.shutdown().await;
}

#[tokio::test]
async fn returns_stale_cache_when_server_errors() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::json(r#"{"fresh":true}"#)).await;
    let http = client(&cache, 2000, 0);
    let url = server.url("/data");

    let value: serde_json::Value = http
        .get_json("prov", &url, CacheKind::Metadata)
        .await
        .expect("initial");
    assert_eq!(value["fresh"], true);

    let old = SystemTime::now() - Duration::from_secs(31 * 24 * 3600);
    cache
        .write_with_now(
            CacheKind::Metadata,
            "prov",
            &url,
            br#"{"fresh":false,"stale":true}"#,
            old,
        )
        .expect("stale write");
    server.set_response(Response {
        status: 500,
        content_type: "text/plain".to_string(),
        body: b"boom".to_vec(),
        delay: Duration::ZERO,
    });

    let stale: serde_json::Value = http
        .get_json("prov", &url, CacheKind::Metadata)
        .await
        .expect("stale fallback");
    assert_eq!(stale["stale"], true);
    assert_eq!(server.request_count(), 2);
    server.shutdown().await;
}

#[tokio::test]
async fn returns_stale_cache_when_server_is_down() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::bytes(b"offline-data")).await;
    let http = client(&cache, 1000, 0);
    let url = server.url("/offline");

    let first = http
        .get_bytes("prov", &url, CacheKind::Metadata)
        .await
        .expect("initial");
    assert_eq!(first, b"offline-data");
    let old = SystemTime::now() - Duration::from_secs(31 * 24 * 3600);
    cache
        .write_with_now(CacheKind::Metadata, "prov", &url, b"offline-data", old)
        .expect("stale write");
    server.shutdown().await;

    let stale = http
        .get_bytes("prov", &url, CacheKind::Metadata)
        .await
        .expect("offline fallback");
    assert_eq!(stale, b"offline-data");

    let missing_url = url.replace("/offline", "/other");
    let error = http
        .get_bytes("prov", &missing_url, CacheKind::Metadata)
        .await
        .expect_err("no cache for other url");
    assert!(
        matches!(error, MetadataError::Http(_) | MetadataError::Timeout),
        "expected network error for unreachable server, got: {error:?}"
    );
}

#[tokio::test]
async fn maps_timeout_to_timeout_error() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let mut response = Response::bytes(b"slow");
    response.delay = Duration::from_millis(500);
    let server = TestServer::start(response).await;
    let http = client(&cache, 120, 0);
    let url = server.url("/slow");

    let error = http
        .get_bytes("prov", &url, CacheKind::Metadata)
        .await
        .expect_err("timeout");
    assert!(matches!(error, MetadataError::Timeout), "error: {error:?}");
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn server_error_without_cache_is_returned() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response {
        status: 503,
        content_type: "text/plain".to_string(),
        body: b"unavailable".to_vec(),
        delay: Duration::ZERO,
    })
    .await;
    let http = client(&cache, 1000, 0);
    let error = http
        .get_bytes("prov", &server.url("/fail"), CacheKind::Metadata)
        .await
        .expect_err("server error");
    assert!(matches!(error, MetadataError::Http(_)), "error: {error:?}");
    server.shutdown().await;
}

#[tokio::test]
async fn invalid_json_returns_json_error() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::bytes(b"not-json")).await;
    let http = client(&cache, 1000, 0);
    let error = http
        .get_json::<serde_json::Value>("prov", &server.url("/bad"), CacheKind::Metadata)
        .await
        .expect_err("json error");
    assert!(matches!(error, MetadataError::Json(_)), "error: {error:?}");
    server.shutdown().await;
}

#[tokio::test]
async fn rate_limit_spaces_network_requests() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::bytes(b"ok")).await;
    let interval = Duration::from_millis(150);
    let http = client(&cache, 2000, interval.as_millis() as u64);

    http.get_bytes("rate", &server.url("/one"), CacheKind::Metadata)
        .await
        .expect("first");
    http.get_bytes("rate", &server.url("/two"), CacheKind::Metadata)
        .await
        .expect("second");

    let times = server.request_times();
    assert_eq!(times.len(), 2);
    assert_eq!(server.request_count(), 2);
    let elapsed = times[1].duration_since(times[0]);
    assert!(
        elapsed >= interval - Duration::from_millis(15),
        "elapsed {elapsed:?}"
    );
    server.shutdown().await;
}

#[tokio::test]
async fn cache_hit_does_not_wait_for_rate_limit() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let server = TestServer::start(Response::bytes(b"cached")).await;
    let http = client(&cache, 2000, 500);
    let url = server.url("/cached");

    http.get_bytes("prov", &url, CacheKind::Metadata)
        .await
        .expect("first");
    let started = std::time::Instant::now();
    http.get_bytes("prov", &url, CacheKind::Metadata)
        .await
        .expect("cached");
    assert!(started.elapsed() < Duration::from_millis(200));
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}
