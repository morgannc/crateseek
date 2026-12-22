use crate::db::{Database, now_seconds};
use crate::error::CoreError;
use crateseek_metadata::{
    MATCH_THRESHOLD, normalize_artist, normalize_title, parse_filename, similarity,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishlistItem {
    pub id: i64,
    pub artist: String,
    pub title: String,
    pub cover_provider: Option<String>,
    pub cover_release_id: Option<String>,
    pub note: Option<String>,
    pub owned: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

impl WishlistItem {
    pub fn search_query(&self) -> String {
        wishlist_search_query(&self.artist, &self.title)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewWishlistItem {
    pub artist: String,
    pub title: String,
    pub cover_provider: Option<String>,
    pub cover_release_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Clone)]
pub struct WishlistManager {
    db: Database,
}

fn clean_owned(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn item_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<WishlistItem, CoreError> {
    Ok(WishlistItem {
        id: row.try_get("id")?,
        artist: row.try_get("artist")?,
        title: row.try_get("title")?,
        cover_provider: row.try_get("cover_provider")?,
        cover_release_id: row.try_get("cover_release_id")?,
        note: row.try_get("note")?,
        owned: row.try_get::<i64, _>("owned")? != 0,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

pub fn wishlist_search_query(artist: &str, title: &str) -> String {
    let artist = normalize_artist(artist);
    let title = normalize_title(title);
    match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} {title}"),
        (false, true) => artist,
        (true, false) => title,
        (true, true) => String::new(),
    }
}

impl WishlistManager {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    pub async fn add_from_search_path(&self, path: &str) -> Result<WishlistItem, CoreError> {
        let parsed = parse_filename(path);
        let artist = parsed
            .artist
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Unknown")
            .to_owned();
        let title = parsed.title.trim().to_owned();
        if title.is_empty() {
            return Err(CoreError::InvalidInput(
                "wishlist title is required".to_owned(),
            ));
        }
        self.add(&NewWishlistItem {
            artist,
            title,
            cover_provider: None,
            cover_release_id: None,
            note: None,
        })
        .await
    }

    pub async fn add(&self, item: &NewWishlistItem) -> Result<WishlistItem, CoreError> {
        let artist = item.artist.trim();
        let title = item.title.trim();
        if artist.is_empty() || title.is_empty() {
            return Err(CoreError::InvalidInput(
                "wishlist artist and title are required".to_owned(),
            ));
        }
        let now = now_seconds();
        let cover_provider = clean_owned(item.cover_provider.clone());
        let cover_release_id = clean_owned(item.cover_release_id.clone());
        let note = clean_owned(item.note.clone());
        let result = sqlx::query(
            "INSERT INTO wishlist \
             (artist, title, cover_provider, cover_release_id, note, owned, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, 0, ?, ?)",
        )
        .bind(artist)
        .bind(title)
        .bind(&cover_provider)
        .bind(&cover_release_id)
        .bind(&note)
        .bind(now)
        .bind(now)
        .execute(self.db.pool())
        .await?;
        let id = result.last_insert_rowid();
        Ok(WishlistItem {
            id,
            artist: artist.to_string(),
            title: title.to_string(),
            cover_provider,
            cover_release_id,
            note,
            owned: false,
            created_at: now,
            updated_at: now,
        })
    }

    pub async fn list(&self) -> Result<Vec<WishlistItem>, CoreError> {
        let rows = sqlx::query(
            "SELECT id, artist, title, cover_provider, cover_release_id, note, owned, \
             created_at, updated_at FROM wishlist ORDER BY id ASC",
        )
        .fetch_all(self.db.pool())
        .await?;
        rows.iter().map(item_from_row).collect()
    }

    pub async fn get(&self, id: i64) -> Result<Option<WishlistItem>, CoreError> {
        let row = sqlx::query(
            "SELECT id, artist, title, cover_provider, cover_release_id, note, owned, \
             created_at, updated_at FROM wishlist WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.db.pool())
        .await?;
        match row {
            Some(row) => Ok(Some(item_from_row(&row)?)),
            None => Ok(None),
        }
    }

    pub async fn delete(&self, id: i64) -> Result<bool, CoreError> {
        let result = sqlx::query("DELETE FROM wishlist WHERE id = ?")
            .bind(id)
            .execute(self.db.pool())
            .await?;
        Ok(result.rows_affected() > 0)
    }

    pub async fn mark_owned_for_download(&self, file_path: &Path) -> Result<Vec<i64>, CoreError> {
        let items = self.list().await?;
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let candidates = download_candidates(file_path);
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        let now = now_seconds();
        let mut marked = Vec::new();
        for item in items.into_iter().filter(|item| !item.owned) {
            let matches = candidates
                .iter()
                .any(|(artist, title)| wishlist_matches(&item, artist.as_deref(), title));
            if !matches {
                continue;
            }
            let result = sqlx::query(
                "UPDATE wishlist SET owned = 1, updated_at = ? WHERE id = ? AND owned = 0",
            )
            .bind(now)
            .bind(item.id)
            .execute(self.db.pool())
            .await?;
            if result.rows_affected() > 0 {
                marked.push(item.id);
            }
        }
        Ok(marked)
    }
}

fn download_candidates(path: &Path) -> Vec<(Option<String>, String)> {
    let mut candidates = Vec::new();
    let probe = crateseek_audio::probe_audio(path);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let parsed = file_name.map(parse_filename);
    let parsed_artist = parsed
        .as_ref()
        .and_then(|parsed| clean_owned(parsed.artist.clone()));
    let parsed_title = parsed
        .as_ref()
        .map(|parsed| parsed.title.trim())
        .filter(|title| !title.is_empty())
        .map(str::to_string);
    if let Some(title) = &parsed_title {
        candidates.push((parsed_artist.clone(), title.clone()));
    }
    let tag_artist = clean_owned(probe.artist);
    let tag_title = clean_owned(probe.title);
    if let Some(artist) = &tag_artist
        && let Some(title) = &parsed_title
    {
        candidates.push((Some(artist.clone()), title.clone()));
    }
    if let Some(title) = tag_title {
        let artist = tag_artist.or(parsed_artist);
        candidates.push((artist, title));
    }
    if candidates.is_empty()
        && let Some(name) = file_name
    {
        candidates.push((None, name.to_string()));
    }
    candidates
}

fn wishlist_matches(item: &WishlistItem, artist: Option<&str>, title: &str) -> bool {
    let Some(artist) = artist.map(str::trim).filter(|value| !value.is_empty()) else {
        return false;
    };
    if normalize_artist(artist).is_empty() || normalize_title(title).is_empty() {
        return false;
    }
    if normalize_artist(&item.artist).is_empty() || normalize_title(&item.title).is_empty() {
        return false;
    }
    similarity(&item.artist, artist) >= MATCH_THRESHOLD
        && similarity(&item.title, title) >= MATCH_THRESHOLD
}
