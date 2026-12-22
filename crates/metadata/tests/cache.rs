use crateseek_metadata::{CacheKind, DiskCache, cache_key};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tempfile::tempdir;

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

#[test]
fn cache_ttls_match_policy() {
    assert_eq!(
        CacheKind::Metadata.ttl(),
        Duration::from_secs(30 * 24 * 3600)
    );
    assert_eq!(CacheKind::Cover.ttl(), Duration::from_secs(30 * 24 * 3600));
    assert_eq!(CacheKind::News.ttl(), Duration::from_secs(6 * 3600));
}

#[test]
fn cache_key_is_sha256_hex_of_provider_and_url() {
    assert_eq!(
        cache_key("a", "bc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(cache_key("ab", "c").len(), 64);
    assert_ne!(
        cache_key("provider", "url-a"),
        cache_key("provider", "url-b")
    );
    assert_ne!(cache_key("a", "url"), cache_key("b", "url"));
}

#[test]
fn fresh_entry_expires_after_ttl_and_stale_remains_readable() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path().join("nested/cache"));
    let now = at(1_700_000_000);
    cache
        .write_with_now(CacheKind::Metadata, "prov", "https://x/a", b"payload", now)
        .expect("write");

    assert_eq!(
        cache.read_fresh_with_now(CacheKind::Metadata, "prov", "https://x/a", now),
        Some(b"payload".to_vec())
    );
    let almost = now + Duration::from_secs(30 * 24 * 3600 - 1);
    assert_eq!(
        cache.read_fresh_with_now(CacheKind::Metadata, "prov", "https://x/a", almost),
        Some(b"payload".to_vec())
    );
    let expired = now + Duration::from_secs(30 * 24 * 3600);
    assert_eq!(
        cache.read_fresh_with_now(CacheKind::Metadata, "prov", "https://x/a", expired),
        None
    );
    assert_eq!(
        cache.read_stale("prov", "https://x/a"),
        Some(b"payload".to_vec())
    );
}

#[test]
fn news_entries_expire_after_six_hours() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let now = at(1_700_000_000);
    cache
        .write_with_now(CacheKind::News, "news", "https://x/feed", b"<xml/>", now)
        .expect("write");

    assert_eq!(
        cache.read_fresh_with_now(
            CacheKind::News,
            "news",
            "https://x/feed",
            now + Duration::from_secs(6 * 3600 - 1)
        ),
        Some(b"<xml/>".to_vec())
    );
    assert_eq!(
        cache.read_fresh_with_now(
            CacheKind::News,
            "news",
            "https://x/feed",
            now + Duration::from_secs(6 * 3600)
        ),
        None
    );
    assert_eq!(
        cache.read_stale("news", "https://x/feed"),
        Some(b"<xml/>".to_vec())
    );
}

#[test]
fn missing_entry_returns_none() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    assert_eq!(
        cache.read_fresh(CacheKind::Cover, "prov", "https://x/missing"),
        None
    );
    assert_eq!(cache.read_stale("prov", "https://x/missing"), None);
}

#[test]
fn overwrite_replaces_value_and_timestamp() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    let first = at(1_700_000_000);
    let second = first + Duration::from_secs(100);
    cache
        .write_with_now(CacheKind::Cover, "art", "https://x/img", b"one", first)
        .expect("write");
    cache
        .write_with_now(CacheKind::Cover, "art", "https://x/img", b"two", second)
        .expect("write");
    assert_eq!(
        cache.read_fresh_with_now(CacheKind::Cover, "art", "https://x/img", second),
        Some(b"two".to_vec())
    );
    let after_ttl = first + Duration::from_secs(30 * 24 * 3600 + 1000);
    let fresh_at_second = second + Duration::from_secs(30 * 24 * 3600 - 1);
    assert!(after_ttl > fresh_at_second);
    assert_eq!(
        cache.read_fresh_with_now(CacheKind::Cover, "art", "https://x/img", fresh_at_second),
        Some(b"two".to_vec())
    );
    assert_eq!(
        cache.read_fresh_with_now(CacheKind::Cover, "art", "https://x/img", after_ttl),
        None
    );
}

#[test]
fn entries_are_isolated_by_provider_and_url() {
    let dir = tempdir().expect("tempdir");
    let cache = DiskCache::new(dir.path());
    cache
        .write(CacheKind::Metadata, "a", "https://x/1", b"a1")
        .expect("write");
    cache
        .write(CacheKind::Metadata, "b", "https://x/1", b"b1")
        .expect("write");
    cache
        .write(CacheKind::Metadata, "a", "https://x/2", b"a2")
        .expect("write");
    assert_eq!(
        cache.read_fresh(CacheKind::Metadata, "a", "https://x/1"),
        Some(b"a1".to_vec())
    );
    assert_eq!(
        cache.read_fresh(CacheKind::Metadata, "b", "https://x/1"),
        Some(b"b1".to_vec())
    );
    assert_eq!(
        cache.read_fresh(CacheKind::Metadata, "a", "https://x/2"),
        Some(b"a2".to_vec())
    );
    assert!(cache.root().exists());
}
