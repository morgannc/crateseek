use crate::db::Database;
use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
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
        match self.db.get_setting(SETTINGS_KEY).await? {
            Some(raw) => {
                let settings: Settings = serde_json::from_str(&raw)?;
                Ok(settings)
            }
            None => Ok(Settings::default()),
        }
    }

    pub async fn save(&self, settings: &Settings) -> Result<(), CoreError> {
        settings.validate()?;
        let raw = serde_json::to_string(settings)?;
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
}
