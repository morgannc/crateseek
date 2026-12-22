use crate::error::MetadataError;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tracing::{debug, warn};

const BACKOFF_MULTIPLIERS: [u32; 4] = [1, 2, 5, 15];

#[derive(Clone, Copy)]
struct Backoff {
    until: Instant,
    failures: usize,
}

pub(super) struct ProviderCooldown {
    base: Duration,
    cap: Duration,
    state: Mutex<HashMap<&'static str, Backoff>>,
}

impl ProviderCooldown {
    pub fn new(base: Duration) -> Self {
        let cap = base.saturating_mul(BACKOFF_MULTIPLIERS[BACKOFF_MULTIPLIERS.len() - 1]);
        Self::with_cap(base, cap)
    }

    pub fn with_cap(base: Duration, cap: Duration) -> Self {
        Self {
            base,
            cap,
            state: Mutex::new(HashMap::new()),
        }
    }

    pub fn skip(&self, provider: &'static str) -> bool {
        let now = Instant::now();
        let guard = self.lock();
        let Some(entry) = guard.get(provider) else {
            return false;
        };
        if now >= entry.until {
            return false;
        }
        debug!(provider, "metadata provider backed off; skipping");
        true
    }

    pub fn success(&self, provider: &'static str) {
        self.lock().remove(provider);
    }

    pub fn failure(&self, provider: &'static str, error: &MetadataError) {
        if !is_transient(error) {
            debug!(provider, %error, "provider request failed");
            return;
        }
        let now = Instant::now();
        let mut guard = self.lock();
        if let Some(entry) = guard.get(provider)
            && now < entry.until
        {
            debug!(provider, %error, "provider still backed off");
            return;
        }
        let failures = guard
            .get(provider)
            .map_or(1, |entry| entry.failures.saturating_add(1));
        let delay = self.delay_for(failures);
        guard.insert(
            provider,
            Backoff {
                until: now + delay,
                failures,
            },
        );
        warn!(
            provider,
            %error,
            backoff_secs = delay.as_secs(),
            failures,
            "provider unavailable; backing off"
        );
    }

    fn delay_for(&self, failures: usize) -> Duration {
        let index = failures
            .saturating_sub(1)
            .min(BACKOFF_MULTIPLIERS.len() - 1);
        self.base
            .saturating_mul(BACKOFF_MULTIPLIERS[index])
            .min(self.cap)
    }

    pub fn record<T>(&self, provider: &'static str, result: &Result<T, MetadataError>) {
        match result {
            Ok(_) => self.success(provider),
            Err(error) => self.failure(provider, error),
        }
    }

    pub fn unavailable(&self, provider: &'static str) -> MetadataError {
        MetadataError::Cache(format!("provider {provider} unavailable; backing off"))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<&'static str, Backoff>> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

fn is_transient(error: &MetadataError) -> bool {
    matches!(
        error,
        MetadataError::Http(_)
            | MetadataError::Timeout
            | MetadataError::Io(_)
            | MetadataError::Json(_)
    )
}

#[cfg(test)]
mod tests {
    use super::ProviderCooldown;
    use crate::cache::DiskCache;
    use crate::error::MetadataError;
    use crate::http::HttpClient;
    use crate::model::{Release, TrackQuery};
    use crate::provider::{MetadataProvider, ProviderCapabilities};
    use crate::service::MetadataService;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    #[derive(Clone, Copy)]
    enum Failure {
        InvalidInput,
        Timeout,
    }

    struct FakeProvider {
        id: &'static str,
        caps: ProviderCapabilities,
        genres: Vec<String>,
        news: Vec<Release>,
        failure: Mutex<Option<Failure>>,
        genre_calls: AtomicUsize,
        news_calls: AtomicUsize,
    }

    impl FakeProvider {
        fn new(id: &'static str, caps: ProviderCapabilities) -> Self {
            Self {
                id,
                caps,
                genres: Vec::new(),
                news: Vec::new(),
                failure: Mutex::new(None),
                genre_calls: AtomicUsize::new(0),
                news_calls: AtomicUsize::new(0),
            }
        }

        fn set_failure(&self, failure: Option<Failure>) {
            *self.failure.lock().expect("lock") = failure;
        }

        fn result<T: Clone>(&self, value: &T) -> Result<T, MetadataError> {
            match *self.failure.lock().expect("lock") {
                None => Ok(value.clone()),
                Some(Failure::InvalidInput) => Err(MetadataError::InvalidInput("fail".into())),
                Some(Failure::Timeout) => Err(MetadataError::Timeout),
            }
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

        async fn genres(&self, _query: &TrackQuery) -> Result<Vec<String>, MetadataError> {
            self.genre_calls.fetch_add(1, Ordering::SeqCst);
            self.result(&self.genres)
        }

        async fn new_releases(&self, _limit: usize) -> Result<Vec<Release>, MetadataError> {
            self.news_calls.fetch_add(1, Ordering::SeqCst);
            self.result(&self.news)
        }
    }

    fn release(id: &str, date: &str) -> Release {
        Release {
            id: id.into(),
            title: id.into(),
            artist: "Artist".into(),
            release_date: Some(date.into()),
            ..Default::default()
        }
    }

    fn service_with(
        providers: Vec<Arc<FakeProvider>>,
        cooldown: Duration,
    ) -> (tempfile::TempDir, MetadataService) {
        let dir = tempfile::tempdir().expect("tempdir");
        let http = Arc::new(
            HttpClient::with_options(
                DiskCache::new(dir.path()),
                Duration::from_secs(2),
                Duration::ZERO,
            )
            .expect("http"),
        );
        let providers: Vec<Arc<dyn MetadataProvider>> = providers
            .into_iter()
            .map(|provider| provider as Arc<dyn MetadataProvider>)
            .collect();
        let service =
            MetadataService::with_providers(providers, http).with_provider_cooldown(cooldown);
        (dir, service)
    }

    #[tokio::test]
    async fn genre_cooldown_skips_backs_off_and_recovers() {
        let caps = ProviderCapabilities {
            genres: true,
            ..Default::default()
        };
        let flaky = Arc::new(FakeProvider {
            genres: vec!["House".into()],
            ..FakeProvider::new("deezer", caps)
        });
        flaky.set_failure(Some(Failure::Timeout));
        let fallback = Arc::new(FakeProvider {
            genres: vec!["Jazz".into()],
            ..FakeProvider::new("itunes", caps)
        });
        let (_dir, service) = service_with(
            vec![Arc::clone(&flaky), Arc::clone(&fallback)],
            Duration::from_millis(40),
        );
        let query = TrackQuery::default();
        assert_eq!(service.resolve_genre(&query).await, "jazz");
        assert_eq!(service.resolve_genre(&query).await, "jazz");
        assert_eq!(flaky.genre_calls.load(Ordering::SeqCst), 1);
        assert_eq!(fallback.genre_calls.load(Ordering::SeqCst), 2);
        tokio::time::sleep(Duration::from_millis(70)).await;
        flaky.set_failure(None);
        assert_eq!(service.resolve_genre(&query).await, "house");
        assert_eq!(flaky.genre_calls.load(Ordering::SeqCst), 2);
        assert_eq!(fallback.genre_calls.load(Ordering::SeqCst), 2);
        flaky.set_failure(Some(Failure::Timeout));
        assert_eq!(service.resolve_genre(&query).await, "jazz");
        assert_eq!(flaky.genre_calls.load(Ordering::SeqCst), 3);
        assert_eq!(service.resolve_genre(&query).await, "jazz");
        assert_eq!(flaky.genre_calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn news_cooldown_skips_backs_off_and_recovers() {
        let caps = ProviderCapabilities {
            new_releases: true,
            ..Default::default()
        };
        let flaky = Arc::new(FakeProvider {
            news: vec![release("f1", "2026-02-01")],
            ..FakeProvider::new("deezer", caps)
        });
        flaky.set_failure(Some(Failure::Timeout));
        let fallback = Arc::new(FakeProvider {
            news: vec![release("b1", "2026-01-01")],
            ..FakeProvider::new("itunes", caps)
        });
        let (_dir, service) = service_with(
            vec![Arc::clone(&flaky), Arc::clone(&fallback)],
            Duration::from_millis(40),
        );
        assert_eq!(service.news().await[0].id, "b1");
        assert_eq!(service.news().await[0].id, "b1");
        assert_eq!(flaky.news_calls.load(Ordering::SeqCst), 1);
        assert_eq!(fallback.news_calls.load(Ordering::SeqCst), 2);
        tokio::time::sleep(Duration::from_millis(70)).await;
        flaky.set_failure(None);
        assert_eq!(service.news().await[0].id, "f1");
        assert_eq!(flaky.news_calls.load(Ordering::SeqCst), 2);
        assert_eq!(service.news().await[0].id, "f1");
        assert_eq!(flaky.news_calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn invalid_input_errors_do_not_trigger_cooldown() {
        let caps = ProviderCapabilities {
            genres: true,
            new_releases: true,
            ..Default::default()
        };
        let bad = Arc::new(FakeProvider::new("deezer", caps));
        bad.set_failure(Some(Failure::InvalidInput));
        let fallback = Arc::new(FakeProvider {
            genres: vec!["Jazz".into()],
            news: vec![release("b1", "2026-01-01")],
            ..FakeProvider::new("itunes", caps)
        });
        let (_dir, service) = service_with(
            vec![Arc::clone(&bad), Arc::clone(&fallback)],
            Duration::from_secs(60),
        );
        let query = TrackQuery::default();
        assert_eq!(service.resolve_genre(&query).await, "jazz");
        assert_eq!(service.resolve_genre(&query).await, "jazz");
        assert_eq!(bad.genre_calls.load(Ordering::SeqCst), 2);
        assert_eq!(service.news().await.len(), 1);
        assert_eq!(service.news().await.len(), 1);
        assert_eq!(bad.news_calls.load(Ordering::SeqCst), 2);
    }

    fn failures(cooldown: &ProviderCooldown, provider: &'static str) -> usize {
        cooldown
            .lock()
            .get(provider)
            .map_or(0, |entry| entry.failures)
    }

    fn expire(cooldown: &ProviderCooldown, provider: &'static str) {
        let mut guard = cooldown.lock();
        if let Some(entry) = guard.get_mut(provider) {
            entry.until = Instant::now() - Duration::from_secs(1);
        }
    }

    #[test]
    fn default_cooldown_is_sixty_seconds() {
        assert_eq!(MetadataService::PROVIDER_COOLDOWN, Duration::from_secs(60));
        assert_eq!(
            MetadataService::PROVIDER_COOLDOWN_CAP,
            Duration::from_secs(15 * 60)
        );
    }

    #[test]
    fn backoff_schedule_escalates_to_cap() {
        let cooldown = ProviderCooldown::new(MetadataService::PROVIDER_COOLDOWN);
        let expected = [60, 120, 300, 900, 900, 900];
        for (index, secs) in expected.into_iter().enumerate() {
            assert_eq!(
                cooldown.delay_for(index + 1),
                Duration::from_secs(secs),
                "failure {}",
                index + 1
            );
        }
    }

    #[test]
    fn explicit_cap_and_custom_base_are_respected() {
        let capped = ProviderCooldown::with_cap(Duration::from_secs(60), Duration::from_secs(120));
        assert_eq!(capped.delay_for(1), Duration::from_secs(60));
        assert_eq!(capped.delay_for(2), Duration::from_secs(120));
        assert_eq!(capped.delay_for(3), Duration::from_secs(120));
        let short = ProviderCooldown::new(Duration::from_millis(40));
        assert_eq!(short.delay_for(1), Duration::from_millis(40));
        assert_eq!(short.delay_for(2), Duration::from_millis(80));
        assert_eq!(short.delay_for(3), Duration::from_millis(200));
        assert_eq!(short.delay_for(4), Duration::from_millis(600));
    }

    #[test]
    fn failure_escalates_and_success_resets() {
        let cooldown = ProviderCooldown::new(Duration::from_secs(60));
        let error = MetadataError::Timeout;
        cooldown.failure("musicbrainz", &error);
        assert!(cooldown.skip("musicbrainz"));
        assert_eq!(failures(&cooldown, "musicbrainz"), 1);
        expire(&cooldown, "musicbrainz");
        assert!(!cooldown.skip("musicbrainz"));
        cooldown.failure("musicbrainz", &error);
        assert_eq!(failures(&cooldown, "musicbrainz"), 2);
        expire(&cooldown, "musicbrainz");
        cooldown.failure("musicbrainz", &error);
        assert_eq!(failures(&cooldown, "musicbrainz"), 3);
        assert!(cooldown.skip("musicbrainz"));
        cooldown.failure("musicbrainz", &error);
        assert_eq!(failures(&cooldown, "musicbrainz"), 3);
        cooldown.success("musicbrainz");
        assert!(!cooldown.skip("musicbrainz"));
        assert_eq!(failures(&cooldown, "musicbrainz"), 0);
        cooldown.failure("musicbrainz", &error);
        assert_eq!(failures(&cooldown, "musicbrainz"), 1);
    }
}
