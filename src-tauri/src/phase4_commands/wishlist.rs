use super::{
    MAX_NOTE_CHARS, MAX_PATH_CHARS, MAX_PROVIDER_CHARS, MAX_PROVIDER_ID_CHARS, MAX_TEXT_CHARS,
    clean_optional_text, map_core_error, validate_id, validate_text,
};
use crate::dto::{NewWishlistItemInput, WishlistItemDto};
use crate::{AppError, AppState};
use crateseek_core::NewWishlistItem;
use tauri::State;

fn validate_wishlist_input(input: NewWishlistItemInput) -> Result<NewWishlistItem, AppError> {
    let artist = validate_text(&input.artist, MAX_TEXT_CHARS, "wishlist artist")?;
    let title = validate_text(&input.title, MAX_TEXT_CHARS, "wishlist title")?;
    let cover_provider = clean_optional_text(
        input.cover_provider,
        MAX_PROVIDER_CHARS,
        "wishlist cover provider",
    )?;
    let cover_release_id = clean_optional_text(
        input.cover_release_id,
        MAX_PROVIDER_ID_CHARS,
        "wishlist cover release id",
    )?;
    let note = clean_optional_text(input.note, MAX_NOTE_CHARS, "wishlist note")?;
    Ok(NewWishlistItem {
        artist,
        title,
        cover_provider,
        cover_release_id,
        note,
    })
}

fn validate_search_path(raw: &str) -> Result<String, AppError> {
    let value = raw.trim();
    if value.is_empty()
        || value.chars().count() > MAX_PATH_CHARS
        || value.chars().any(char::is_control)
    {
        return Err(AppError::new("INVALID_INPUT", "invalid search path"));
    }
    Ok(value.to_owned())
}

#[tauri::command]
pub async fn list_wishlist(state: State<'_, AppState>) -> Result<Vec<WishlistItemDto>, AppError> {
    let engine = state.engine.lock().await;
    let items = engine.wishlist().list().await.map_err(map_core_error)?;
    Ok(items.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn add_wishlist_item(
    state: State<'_, AppState>,
    input: NewWishlistItemInput,
) -> Result<WishlistItemDto, AppError> {
    let item = validate_wishlist_input(input)?;
    let engine = state.engine.lock().await;
    let added = engine.wishlist().add(&item).await.map_err(map_core_error)?;
    Ok(added.into())
}

#[tauri::command]
pub async fn add_wishlist_from_search(
    state: State<'_, AppState>,
    path: String,
) -> Result<WishlistItemDto, AppError> {
    let path = validate_search_path(&path)?;
    let engine = state.engine.lock().await;
    let added = engine
        .wishlist()
        .add_from_search_path(&path)
        .await
        .map_err(map_core_error)?;
    Ok(added.into())
}

#[tauri::command]
pub async fn delete_wishlist_item(state: State<'_, AppState>, id: i64) -> Result<bool, AppError> {
    let id = validate_id(id, "wishlist item")?;
    let engine = state.engine.lock().await;
    engine.wishlist().delete(id).await.map_err(map_core_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_wishlist_input() {
        let valid = NewWishlistItemInput {
            artist: "Artist".into(),
            title: "Title".into(),
            cover_provider: Some("deezer".into()),
            cover_release_id: Some("123".into()),
            note: Some("note".into()),
        };
        assert!(validate_wishlist_input(valid).is_ok());
        let missing = NewWishlistItemInput {
            artist: " ".into(),
            title: "Title".into(),
            cover_provider: None,
            cover_release_id: None,
            note: None,
        };
        assert!(validate_wishlist_input(missing).is_err());
        let long_note = NewWishlistItemInput {
            artist: "Artist".into(),
            title: "Title".into(),
            cover_provider: None,
            cover_release_id: None,
            note: Some("a".repeat(MAX_NOTE_CHARS + 1)),
        };
        assert!(validate_wishlist_input(long_note).is_err());
    }

    #[test]
    fn validates_search_path() {
        assert_eq!(
            validate_search_path("  Music/Artist - Title.mp3  ").expect("valid"),
            "Music/Artist - Title.mp3"
        );
        assert!(validate_search_path("   ").is_err());
        assert!(validate_search_path("bad\npath").is_err());
        assert!(validate_search_path(&"a".repeat(MAX_PATH_CHARS + 1)).is_err());
    }
}
