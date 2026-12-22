use crateseek_core::{NewWishlistItem, WishlistItem};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct WishlistItemDto {
    #[ts(type = "number")]
    pub id: i64,
    pub artist: String,
    pub title: String,
    pub cover_provider: Option<String>,
    pub cover_release_id: Option<String>,
    pub note: Option<String>,
    pub owned: bool,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
}

impl From<WishlistItem> for WishlistItemDto {
    fn from(value: WishlistItem) -> Self {
        Self {
            id: value.id,
            artist: value.artist,
            title: value.title,
            cover_provider: value.cover_provider,
            cover_release_id: value.cover_release_id,
            note: value.note,
            owned: value.owned,
            created_at: value.created_at,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct NewWishlistItemInput {
    pub artist: String,
    pub title: String,
    pub cover_provider: Option<String>,
    pub cover_release_id: Option<String>,
    pub note: Option<String>,
}

impl From<NewWishlistItemInput> for NewWishlistItem {
    fn from(value: NewWishlistItemInput) -> Self {
        Self {
            artist: value.artist,
            title: value.title,
            cover_provider: value.cover_provider,
            cover_release_id: value.cover_release_id,
            note: value.note,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wishlist_converts_item_and_input() {
        let input = NewWishlistItemInput {
            artist: "A".into(),
            title: "T".into(),
            cover_provider: Some("deezer".into()),
            cover_release_id: Some("9".into()),
            note: Some("note".into()),
        };
        let core_input: NewWishlistItem = input.into();
        assert_eq!(core_input.cover_release_id.as_deref(), Some("9"));
        let dto: WishlistItemDto = WishlistItem {
            id: 2,
            artist: "A".into(),
            title: "T".into(),
            cover_provider: Some("deezer".into()),
            cover_release_id: Some("9".into()),
            note: None,
            owned: true,
            created_at: 1,
            updated_at: 2,
        }
        .into();
        assert_eq!(dto.id, 2);
        assert!(dto.owned);
    }
}
