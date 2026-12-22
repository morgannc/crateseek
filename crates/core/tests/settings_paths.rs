use crateseek_core::{Database, Engine, MemoryPasswordStore, Settings, expand_tilde};
use std::path::PathBuf;
use std::sync::Arc;

#[tokio::test]
async fn update_settings_persists_expanded_tilde_paths() {
    let db = Database::in_memory().await.expect("db");
    let mut engine = Engine::new(db.clone(), Arc::new(MemoryPasswordStore::available()))
        .await
        .expect("engine");
    let download = PathBuf::from("~/crateseek-downloads-test");
    let music = PathBuf::from("~/crateseek-music-test");
    engine
        .update_settings(
            Settings {
                username: "alice".to_owned(),
                download_dir: download.clone(),
                share_folders: vec![music.clone()],
                first_run_complete: true,
                ..Settings::default()
            },
            None,
        )
        .await
        .expect("update");
    let expected_download = expand_tilde(&download);
    let expected_music = expand_tilde(&music);
    assert_eq!(engine.settings().download_dir, expected_download);
    assert_eq!(
        engine.settings().share_folders,
        vec![expected_music.clone()]
    );
    let raw = db.get_setting("app").await.expect("raw").expect("stored");
    assert!(!raw.contains("~/"));
    let loaded = engine.settings_store().load().await.expect("load");
    assert_eq!(loaded.download_dir, expected_download);
    assert_eq!(loaded.share_folders, vec![expected_music]);
}
