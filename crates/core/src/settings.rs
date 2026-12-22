use crate::db::Database;
use crate::error::CoreError;
use crate::paths::{expand_tilde_with_home, home_dir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SETTINGS_KEY: &str = "app";
const KEYRING_SERVICE: &str = "crateseek";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub username: String,
    pub listen_port: u16,
    pub download_dir: PathBuf,
    pub share_folders: Vec<PathBuf>,
    pub upload_slots: u32,
    pub upload_speed_limit_kbps: Option<u32>,
    pub max_search_results: usize,
    pub blocked_users: Vec<String>,
    pub feed_urls: Vec<String>,
    pub first_run_complete: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            username: String::new(),
            listen_port: 2234,
            download_dir: PathBuf::new(),
            share_folders: Vec::new(),
            upload_slots: 2,
            upload_speed_limit_kbps: None,
            max_search_results: 5000,
            blocked_users: Vec::new(),
            feed_urls: Vec::new(),
            first_run_complete: false,
        }
    }
}

impl Settings {
    pub fn normalize_paths(&mut self) {
        self.normalize_paths_with_home(home_dir().as_deref());
    }

    fn normalize_paths_with_home(&mut self, home: Option<&Path>) {
        self.download_dir = expand_tilde_with_home(&self.download_dir, home);
        for folder in &mut self.share_folders {
            *folder = expand_tilde_with_home(folder, home);
        }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if self.username.trim().is_empty() {
            return Err(CoreError::InvalidInput("username is required".to_owned()));
        }
        if self.username.len() > 30 || !self.username.chars().all(|c| c.is_ascii_graphic()) {
            return Err(CoreError::InvalidInput(
                "username must be at most 30 printable ASCII characters".to_owned(),
            ));
        }
        if self.upload_slots == 0 || self.upload_slots > 50 {
            return Err(CoreError::InvalidInput(
                "upload slots must be between 1 and 50".to_owned(),
            ));
        }
        if self.max_search_results == 0 || self.max_search_results > 100_000 {
            return Err(CoreError::InvalidInput(
                "max search results must be between 1 and 100000".to_owned(),
            ));
        }
        if let Some(limit) = self.upload_speed_limit_kbps
            && (limit == 0 || limit > 10_000_000)
        {
            return Err(CoreError::InvalidInput(
                "upload speed limit is out of range".to_owned(),
            ));
        }
        if self.feed_urls.len() > 20 {
            return Err(CoreError::InvalidInput(
                "at most 20 feed URLs are allowed".to_owned(),
            ));
        }
        for raw in &self.feed_urls {
            validate_feed_url(raw)?;
        }
        Ok(())
    }
}

fn validate_feed_url(raw: &str) -> Result<(), CoreError> {
    let url = raw.trim();
    if url.is_empty() {
        return Err(CoreError::InvalidInput(
            "feed URL must not be empty".to_owned(),
        ));
    }
    if url.chars().count() > 2048 {
        return Err(CoreError::InvalidInput(
            "feed URL must be at most 2048 characters".to_owned(),
        ));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CoreError::InvalidInput(
            "feed URL must not contain whitespace or control characters".to_owned(),
        ));
    }
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(CoreError::InvalidInput(
            "feed URL must start with http:// or https://".to_owned(),
        ));
    }
    Ok(())
}

pub trait PasswordStore: Send + Sync {
    fn get(&self, account: &str) -> Option<String>;
    fn set(&self, account: &str, password: &str) -> bool;
    fn delete(&self, account: &str);
}

pub struct KeyringStore;

impl PasswordStore for KeyringStore {
    fn get(&self, account: &str) -> Option<String> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, account).ok()?;
        entry.get_password().ok()
    }

    fn set(&self, account: &str, password: &str) -> bool {
        match keyring::Entry::new(KEYRING_SERVICE, account) {
            Ok(entry) => entry.set_password(password).is_ok(),
            Err(_) => false,
        }
    }

    fn delete(&self, account: &str) {
        if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, account) {
            let _ = entry.delete_credential();
        }
    }
}

#[derive(Default)]
pub struct MemoryPasswordStore {
    passwords: std::sync::Mutex<std::collections::HashMap<String, String>>,
    available: bool,
}

impl MemoryPasswordStore {
    pub fn available() -> Self {
        Self {
            passwords: std::sync::Mutex::new(std::collections::HashMap::new()),
            available: true,
        }
    }

    pub fn unavailable() -> Self {
        Self {
            passwords: std::sync::Mutex::new(std::collections::HashMap::new()),
            available: false,
        }
    }
}

impl PasswordStore for MemoryPasswordStore {
    fn get(&self, account: &str) -> Option<String> {
        if !self.available {
            return None;
        }
        let guard = match self.passwords.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.get(account).cloned()
    }

    fn set(&self, account: &str, password: &str) -> bool {
        if !self.available {
            return false;
        }
        let mut guard = match self.passwords.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.insert(account.to_owned(), password.to_owned());
        true
    }

    fn delete(&self, account: &str) {
        let mut guard = match self.passwords.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.remove(account);
    }
}

#[derive(Clone)]
pub struct SettingsStore {
    db: Database,
    passwords: Arc<dyn PasswordStore>,
}

impl SettingsStore {
    pub fn new(db: Database, passwords: Arc<dyn PasswordStore>) -> Self {
        Self { db, passwords }
    }

    pub fn with_keyring(db: Database) -> Self {
        Self::new(db, Arc::new(KeyringStore))
    }

    pub async fn load(&self) -> Result<Settings, CoreError> {
        self.load_with_home(home_dir().as_deref()).await
    }

    async fn load_with_home(&self, home: Option<&Path>) -> Result<Settings, CoreError> {
        match self.db.get_setting(SETTINGS_KEY).await? {
            Some(raw) => {
                let mut settings: Settings = serde_json::from_str(&raw)?;
                settings.normalize_paths_with_home(home);
                Ok(settings)
            }
            None => Ok(Settings::default()),
        }
    }

    pub async fn save(&self, settings: &Settings) -> Result<(), CoreError> {
        self.save_with_home(settings, home_dir().as_deref()).await
    }

    async fn save_with_home(
        &self,
        settings: &Settings,
        home: Option<&Path>,
    ) -> Result<(), CoreError> {
        let mut normalized = settings.clone();
        normalized.normalize_paths_with_home(home);
        normalized.validate()?;
        let raw = serde_json::to_string(&normalized)?;
        self.db.set_setting(SETTINGS_KEY, &raw).await?;
        Ok(())
    }

    pub fn get_password(&self, account: &str) -> Option<String> {
        if account.is_empty() {
            return None;
        }
        self.passwords.get(account)
    }

    pub fn save_password(&self, account: &str, password: &str) -> bool {
        if account.is_empty() || password.is_empty() {
            return false;
        }
        self.passwords.set(account, password)
    }

    pub fn delete_password(&self, account: &str) {
        self.passwords.delete(account);
    }
}

#[cfg(test)]
mod tests {
    use super::Settings;
    use std::path::PathBuf;

    fn valid_settings() -> Settings {
        Settings {
            username: "alice".to_owned(),
            ..Settings::default()
        }
    }

    #[test]
    fn feed_urls_default_empty_and_missing_field_deserializes() {
        assert!(Settings::default().feed_urls.is_empty());
        let parsed: Settings = serde_json::from_str(r#"{"username":"alice"}"#).expect("json");
        assert!(parsed.feed_urls.is_empty());
    }

    #[test]
    fn feed_urls_validation_accepts_http_and_https_trimmed() {
        let mut settings = valid_settings();
        settings.feed_urls = vec![
            "https://example.com/feed.xml".to_owned(),
            "  http://example.org/rss  ".to_owned(),
        ];
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn feed_urls_validation_rejects_invalid_entries() {
        let invalid = [
            String::new(),
            "   ".to_owned(),
            "ftp://example.com/feed".to_owned(),
            "example.com/feed".to_owned(),
            "https://exa mple.com/feed".to_owned(),
            "https://example.com/fe\ned".to_owned(),
            format!("https://example.com/{}", "a".repeat(2030)),
        ];
        for url in invalid {
            let mut settings = valid_settings();
            settings.feed_urls = vec![url.clone()];
            assert!(
                matches!(settings.validate(), Err(crate::CoreError::InvalidInput(_))),
                "accepted {url:?}"
            );
        }
        let mut too_many = valid_settings();
        too_many.feed_urls = vec!["https://example.com/feed".to_owned(); 21];
        assert!(matches!(
            too_many.validate(),
            Err(crate::CoreError::InvalidInput(_))
        ));
        let mut max_len = valid_settings();
        max_len.feed_urls = vec![format!("https://example.com/{}", "a".repeat(2028))];
        assert!(max_len.validate().is_ok());
    }

    fn temp_home() -> tempfile::TempDir {
        tempfile::tempdir().expect("temp home")
    }

    #[tokio::test]
    async fn load_and_save_normalize_tilde_paths_with_explicit_home() {
        let temp = temp_home();
        let home = temp.path();
        let db = crate::db::Database::in_memory().await.expect("db");
        let store = crate::settings::SettingsStore::new(
            db.clone(),
            std::sync::Arc::new(crate::settings::MemoryPasswordStore::available()),
        );
        let mut settings = valid_settings();
        settings.download_dir = PathBuf::from("~/Downloads");
        settings.share_folders = vec![PathBuf::from("~/Music"), PathBuf::from("/absolute")];
        store
            .save_with_home(&settings, Some(home))
            .await
            .expect("save");
        let loaded = store.load_with_home(Some(home)).await.expect("load");
        assert_eq!(loaded.download_dir, home.join("Downloads"));
        assert_eq!(
            loaded.share_folders,
            vec![home.join("Music"), PathBuf::from("/absolute")]
        );
        let raw = db.get_setting("app").await.expect("raw").expect("stored");
        assert!(!raw.contains("~/"));
    }

    #[tokio::test]
    async fn load_normalizes_legacy_tilde_settings() {
        let temp = temp_home();
        let home = temp.path();
        let db = crate::db::Database::in_memory().await.expect("db");
        let mut settings = valid_settings();
        settings.download_dir = PathBuf::from("~/Downloads");
        settings.share_folders = vec![PathBuf::from("~/Music")];
        let raw = serde_json::to_string(&settings).expect("json");
        db.set_setting("app", &raw).await.expect("seed");
        let store = crate::settings::SettingsStore::new(
            db,
            std::sync::Arc::new(crate::settings::MemoryPasswordStore::available()),
        );
        let loaded = store.load_with_home(Some(home)).await.expect("load");
        assert_eq!(loaded.download_dir, home.join("Downloads"));
        assert_eq!(loaded.share_folders, vec![home.join("Music")]);
    }

    #[tokio::test]
    async fn normalized_tilde_share_folder_expands_and_scans() {
        let temp = temp_home();
        let home = temp.path();
        let music = home.join("Music");
        std::fs::create_dir_all(&music).expect("music");
        std::fs::write(music.join("song.mp3"), b"audio").expect("song");
        let mut settings = valid_settings();
        settings.share_folders = vec![PathBuf::from("~/Music")];
        settings.normalize_paths_with_home(Some(home));
        assert_eq!(settings.share_folders, vec![music]);
        let db = crate::db::Database::in_memory().await.expect("db");
        let report = crate::shares::scan_shares(&db, &settings.share_folders)
            .await
            .expect("scan");
        assert_eq!(report.added, 1);
        let rows = db.list_shared_files().await.expect("rows");
        assert_eq!(rows.len(), 1);
        assert!(
            rows[0]
                .local_path
                .starts_with(home.to_string_lossy().as_ref())
        );
    }
}
