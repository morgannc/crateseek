use async_trait::async_trait;
use crateseek_core::{
    Database, Engine, FOLLOW_CHECK_INTERVAL_SECS, FollowKind, FollowManager, MemoryPasswordStore,
};
use crateseek_metadata::{
    DiskCache, HttpClient, MetadataError, MetadataProvider, MetadataService, ProviderCapabilities,
    Release, TrackCandidate, TrackQuery,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn release(id: &str, title: &str) -> Release {
    Release {
        id: id.to_string(),
        title: title.to_string(),
        artist: "Daft Punk".to_string(),
        label: Some("Virgin".to_string()),
        release_date: Some("2026-01-01".to_string()),
        source: "fake".to_string(),
        store_url: Some(format!("https://example.com/{id}")),
        ..Default::default()
    }
}

#[tokio::test]
async fn follow_add_dedupes_and_remove_cascades() {
    let db = Database::in_memory().await.expect("db");
    let manager = FollowManager::new(db.clone());
    let first = manager
        .add(FollowKind::Artist, "deezer", "27", "Daft Punk")
        .await
        .expect("add");
    let duplicate = manager
        .add(FollowKind::Artist, "deezer", "27", "Daft Punk")
        .await
        .expect("duplicate");
    assert_eq!(first.id, duplicate.id);
    assert_eq!(manager.list().await.expect("list").len(), 1);
    let label = manager
        .add(FollowKind::Label, "musicbrainz", "27", "Label")
        .await
        .expect("label");
    assert_ne!(first.id, label.id);
    assert_eq!(manager.list().await.expect("list 2").len(), 2);
    let releases = manager
        .process_follow_releases(first.id, &[release("r1", "First")], 100)
        .await
        .expect("process");
    assert!(releases.is_empty());
    assert_eq!(
        manager.list_releases(first.id).await.expect("rows").len(),
        1
    );
    assert!(manager.remove(first.id).await.expect("remove"));
    assert!(
        manager
            .list_releases(first.id)
            .await
            .expect("cascade")
            .is_empty()
    );
    assert!(manager.get(first.id).await.expect("get").is_none());
    assert!(!manager.has_new(first.id).await.expect("no new"));
}

#[tokio::test]
async fn first_check_is_silent_then_new_releases_notify_and_dedupe() {
    let db = Database::in_memory().await.expect("db");
    let manager = FollowManager::new(db);
    let follow = manager
        .add(FollowKind::Artist, "deezer", "27", "Daft Punk")
        .await
        .expect("add");
    let first_batch = [
        release("r1", "One"),
        release("r1", "One Duplicate"),
        release("r2", "Two"),
    ];
    let events = manager
        .process_follow_releases(follow.id, &first_batch, 1_000)
        .await
        .expect("first check");
    assert!(events.is_empty());
    let rows = manager.list_releases(follow.id).await.expect("rows");
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| !row.is_new));
    assert!(!manager.has_new(follow.id).await.expect("has new"));
    let updated = manager.get(follow.id).await.expect("follow").expect("row");
    assert_eq!(updated.last_checked_at, Some(1_000));

    assert!(
        manager
            .list_due(1_000 + FOLLOW_CHECK_INTERVAL_SECS - 1)
            .await
            .expect("not due")
            .is_empty()
    );
    let due = manager
        .list_due(1_000 + FOLLOW_CHECK_INTERVAL_SECS)
        .await
        .expect("due");
    assert_eq!(due.len(), 1);

    let second_batch = [
        release("r1", "One"),
        release("r2", "Two"),
        release("r3", "Three"),
        release("r3", "Three Duplicate"),
    ];
    let now = 1_000 + FOLLOW_CHECK_INTERVAL_SECS;
    let events = manager
        .process_follow_releases(follow.id, &second_batch, now)
        .await
        .expect("second check");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].provider_id, "r3");
    assert_eq!(events[0].provider, "deezer");
    assert!(events[0].is_new);
    assert!(events[0].cover_provider.is_none());
    let rows = manager.list_releases(follow.id).await.expect("rows");
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.iter().filter(|row| row.is_new).count(), 1);
    assert!(manager.has_new(follow.id).await.expect("has new"));
    assert_eq!(manager.mark_new_seen(follow.id).await.expect("seen"), 1);
    assert!(!manager.has_new(follow.id).await.expect("has new cleared"));
    assert!(
        manager
            .list_releases(follow.id)
            .await
            .expect("rows")
            .iter()
            .all(|row| !row.is_new)
    );

    let repeat = manager
        .process_follow_releases(follow.id, &second_batch, now + 10)
        .await
        .expect("repeat");
    assert!(repeat.is_empty());
    assert_eq!(
        manager.list_releases(follow.id).await.expect("rows").len(),
        3
    );
    let updated = manager.get(follow.id).await.expect("follow").expect("row");
    assert_eq!(updated.last_checked_at, Some(now + 10));
}

struct FakeFollowProvider {
    releases: Mutex<Vec<Release>>,
}

#[async_trait]
impl MetadataProvider for FakeFollowProvider {
    fn id(&self) -> &'static str {
        "fake"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            artist_releases_by_id: true,
            ..Default::default()
        }
    }

    async fn search_track(
        &self,
        _query: &TrackQuery,
    ) -> Result<Vec<TrackCandidate>, MetadataError> {
        Ok(Vec::new())
    }

    async fn artist_releases_by_id(&self, _artist_id: &str) -> Result<Vec<Release>, MetadataError> {
        Ok(self.releases.lock().expect("lock").clone())
    }
}

#[tokio::test]
async fn engine_check_follows_schedules_and_returns_new_events() {
    let temp = tempfile::tempdir().expect("temp");
    let db = Database::in_memory().await.expect("db");
    let mut engine = Engine::new(db, Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    let follow = engine
        .follows()
        .add(FollowKind::Artist, "fake", "artist-1", "Fake Artist")
        .await
        .expect("follow");
    let provider = Arc::new(FakeFollowProvider {
        releases: Mutex::new(vec![release("r1", "Old")]),
    });
    let http = Arc::new(
        HttpClient::with_options(
            DiskCache::new(temp.path().join("cache")),
            Duration::from_secs(2),
            Duration::ZERO,
        )
        .expect("http"),
    );
    let service = MetadataService::with_providers(vec![provider.clone()], http);
    assert!(
        engine
            .check_follows(&service, 1_000)
            .await
            .expect("first")
            .is_empty()
    );
    provider
        .releases
        .lock()
        .expect("lock")
        .push(release("r2", "New"));
    assert!(
        engine
            .check_follows(&service, 1_000 + 10)
            .await
            .expect("not due")
            .is_empty()
    );
    let events = engine
        .check_follows(&service, 1_000 + FOLLOW_CHECK_INTERVAL_SECS)
        .await
        .expect("due");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].follow_id, follow.id);
    assert_eq!(events[0].kind, FollowKind::Artist);
    assert_eq!(events[0].follow_name, "Fake Artist");
    assert_eq!(events[0].release.provider_id, "r2");
    assert_eq!(events[0].release.title, "New");
}
