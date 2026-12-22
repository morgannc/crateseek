use std::path::{Path, PathBuf};

pub fn expand_tilde_with_home(path: &Path, home: Option<&Path>) -> PathBuf {
    let Some(home) = home else {
        return path.to_path_buf();
    };
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    let Some(rest) = text.strip_prefix("~") else {
        return path.to_path_buf();
    };
    if rest.is_empty() {
        return home.to_path_buf();
    }
    let Some(rest) = rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\')) else {
        return path.to_path_buf();
    };
    if rest.is_empty() {
        return home.to_path_buf();
    }
    home.join(rest)
}

pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
}

pub fn expand_tilde(path: &Path) -> PathBuf {
    expand_tilde_with_home(path, home_dir().as_deref())
}

pub(crate) fn resolve_existing_path_with_home(raw: &str, home: Option<&Path>) -> Option<PathBuf> {
    let raw_path = PathBuf::from(raw);
    if raw_path.exists() {
        return Some(raw_path);
    }
    let expanded = expand_tilde_with_home(&raw_path, home);
    (expanded != raw_path && expanded.exists()).then_some(expanded)
}

pub fn resolve_existing_path(raw: &str) -> Option<PathBuf> {
    resolve_existing_path_with_home(raw, home_dir().as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_tilde_handles_home_and_separators() {
        let home = Path::new("/tmp/test-home");
        assert_eq!(
            expand_tilde_with_home(Path::new("~"), Some(home)),
            home.to_path_buf()
        );
        assert_eq!(
            expand_tilde_with_home(Path::new("~/Music"), Some(home)),
            home.join("Music")
        );
        assert_eq!(
            expand_tilde_with_home(Path::new(r"~\Music\Album"), Some(home)),
            home.join(r"Music\Album")
        );
        assert_eq!(
            expand_tilde_with_home(Path::new("~/"), Some(home)),
            home.to_path_buf()
        );
    }

    #[test]
    fn expand_tilde_leaves_other_paths_unchanged() {
        let home = Path::new("/tmp/test-home");
        for raw in ["~user/Music", "/absolute/Music", "relative/Music", ""] {
            let path = Path::new(raw);
            assert_eq!(expand_tilde_with_home(path, Some(home)), path);
        }
        assert_eq!(
            expand_tilde_with_home(Path::new("~/Music"), None),
            PathBuf::from("~/Music")
        );
    }

    #[test]
    fn resolve_existing_path_prefers_raw_then_expanded_home() {
        let temp = tempfile::tempdir().expect("temp");
        let home = temp.path().join("home");
        std::fs::create_dir_all(home.join("Music")).expect("home music");
        let music = home.join("Music");
        std::fs::write(music.join("track.mp3"), b"x").expect("track");

        let resolved = resolve_existing_path_with_home("~/Music", Some(&home)).expect("expanded");
        assert_eq!(resolved, music);

        let raw = temp.path().join("legacy");
        std::fs::write(&raw, b"x").expect("legacy");
        let raw_str = raw.to_string_lossy();
        let resolved = resolve_existing_path_with_home(&raw_str, Some(&home)).expect("raw");
        assert_eq!(resolved, raw);

        assert!(resolve_existing_path_with_home("~/Missing", Some(&home)).is_none());
    }
}
