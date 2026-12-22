use crateseek_core::resolve_existing_path;
use std::path::PathBuf;

#[test]
fn resolve_existing_path_prefers_legacy_literal_path() {
    let temp = tempfile::tempdir().expect("temp");
    let legacy = temp.path().join("~");
    std::fs::create_dir_all(&legacy).expect("legacy dir");
    std::fs::write(legacy.join("legacy.txt"), b"legacy").expect("legacy file");
    let original = std::env::current_dir().expect("cwd");
    std::env::set_current_dir(temp.path()).expect("set cwd");
    let resolved = resolve_existing_path("~/legacy.txt");
    std::env::set_current_dir(original).expect("restore cwd");
    assert_eq!(resolved, Some(PathBuf::from("~/legacy.txt")));
}
