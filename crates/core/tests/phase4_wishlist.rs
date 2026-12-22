use crateseek_core::{Database, NewWishlistItem, WishlistManager, wishlist_search_query};
use std::path::Path;

#[tokio::test]
async fn wishlist_crud_and_search_query() {
    let db = Database::in_memory().await.expect("db");
    let manager = WishlistManager::new(db);
    let item = manager
        .add(&NewWishlistItem {
            artist: "  Daft Punk ".to_string(),
            title: " One More Time ".to_string(),
            cover_provider: Some(" deezer ".to_string()),
            cover_release_id: Some(" 302127 ".to_string()),
            note: Some(" vinyl ".to_string()),
        })
        .await
        .expect("add");
    assert_eq!(item.artist, "Daft Punk");
    assert_eq!(item.title, "One More Time");
    assert_eq!(item.cover_provider.as_deref(), Some("deezer"));
    assert_eq!(item.cover_release_id.as_deref(), Some("302127"));
    assert_eq!(item.note.as_deref(), Some("vinyl"));
    assert!(!item.owned);
    assert_eq!(item.search_query(), "daft punk one more time");
    assert_eq!(
        wishlist_search_query("Daft Punk feat. Someone", "One More Time"),
        "daft punk one more time"
    );
    assert_eq!(manager.list().await.expect("list").len(), 1);
    assert!(manager.get(item.id).await.expect("get").is_some());
    let invalid = manager
        .add(&NewWishlistItem {
            artist: " ".to_string(),
            title: "Title".to_string(),
            ..Default::default()
        })
        .await
        .expect_err("invalid");
    assert!(matches!(
        invalid,
        crateseek_core::CoreError::InvalidInput(_)
    ));
    assert!(manager.delete(item.id).await.expect("delete"));
    assert!(manager.list().await.expect("empty").is_empty());
    assert!(!manager.delete(item.id).await.expect("delete missing"));
}

#[tokio::test]
async fn wishlist_marks_matching_downloads_owned_once() {
    let db = Database::in_memory().await.expect("db");
    let manager = WishlistManager::new(db);
    let match_item = manager
        .add(&NewWishlistItem {
            artist: "Daft Punk".to_string(),
            title: "One More Time".to_string(),
            ..Default::default()
        })
        .await
        .expect("matching");
    let other = manager
        .add(&NewWishlistItem {
            artist: "Other Artist".to_string(),
            title: "Different Song".to_string(),
            ..Default::default()
        })
        .await
        .expect("other");
    let non_matching = Path::new("/downloads/Someone Else - Unrelated Track.mp3");
    assert!(
        manager
            .mark_owned_for_download(non_matching)
            .await
            .expect("non match")
            .is_empty()
    );
    assert!(
        !manager
            .get(match_item.id)
            .await
            .expect("get")
            .expect("row")
            .owned
    );

    let matched_path = Path::new("/downloads/daft_punk_-_one_more_time.mp3");
    let marked = manager
        .mark_owned_for_download(matched_path)
        .await
        .expect("mark");
    assert_eq!(marked, vec![match_item.id]);
    assert!(
        manager
            .get(match_item.id)
            .await
            .expect("get")
            .expect("row")
            .owned
    );
    assert!(
        !manager
            .get(other.id)
            .await
            .expect("other")
            .expect("row")
            .owned
    );

    assert!(
        manager
            .mark_owned_for_download(matched_path)
            .await
            .expect("repeat")
            .is_empty()
    );
    assert!(
        manager
            .get(match_item.id)
            .await
            .expect("get")
            .expect("row")
            .owned
    );

    let second_match = manager
        .add(&NewWishlistItem {
            artist: "Daft Punk".to_string(),
            title: "One More Time".to_string(),
            ..Default::default()
        })
        .await
        .expect("second match");
    let marked = manager
        .mark_owned_for_download(Path::new("/downloads/01 - Daft Punk - One More Time.flac"))
        .await
        .expect("mark second");
    assert_eq!(marked, vec![second_match.id]);
    assert!(
        manager
            .get(second_match.id)
            .await
            .expect("get")
            .expect("row")
            .owned
    );
}
