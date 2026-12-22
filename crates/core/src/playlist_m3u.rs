use crate::playlists::PlaylistItem;
use std::path::{Component, Path, PathBuf};

fn sanitize_line(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn sanitize_path_line(input: &str) -> String {
    input.replace(['\r', '\n'], " ").trim().to_string()
}

fn prefix_key(path: &Path) -> Option<std::ffi::OsString> {
    path.components().find_map(|component| match component {
        Component::Prefix(prefix) => Some(prefix.as_os_str().to_os_string()),
        _ => None,
    })
}

fn path_parts(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|component| match component {
            Component::Prefix(prefix) => Some(prefix.as_os_str().to_string_lossy().into_owned()),
            Component::RootDir => Some("/".to_string()),
            Component::CurDir => None,
            Component::ParentDir => Some("..".to_string()),
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
        })
        .collect()
}

fn lexical_relative(base: &Path, target: &Path) -> Option<PathBuf> {
    if base.is_absolute() != target.is_absolute() || prefix_key(base) != prefix_key(target) {
        return None;
    }
    let base_parts = path_parts(base);
    let target_parts = path_parts(target);
    let common = base_parts
        .iter()
        .zip(&target_parts)
        .take_while(|(left, right)| left == right)
        .count();
    let mut out = PathBuf::new();
    for _ in &base_parts[common..] {
        out.push("..");
    }
    for part in &target_parts[common..] {
        out.push(part);
    }
    if out.as_os_str().is_empty() {
        out.push(".");
    }
    Some(out)
}

fn relative_playlist_path(base_dir: &Path, local_path: &str) -> String {
    let target = Path::new(local_path);
    let relative = lexical_relative(base_dir, target).unwrap_or_else(|| target.to_path_buf());
    let text = relative.to_string_lossy().replace('\\', "/");
    sanitize_path_line(&text)
}

pub fn render_m3u8(items: &[PlaylistItem], base_dir: &Path) -> String {
    let mut out = String::from("#EXTM3U\n");
    for item in items {
        let Some(local_path) = item
            .local_path
            .as_deref()
            .map(str::trim)
            .filter(|path| !path.is_empty())
        else {
            continue;
        };
        let seconds = item.duration_ms.unwrap_or(0) / 1000;
        let title = sanitize_line(&item.title);
        let artist = item
            .artist
            .as_deref()
            .map(sanitize_line)
            .unwrap_or_default();
        let display = match (artist.is_empty(), title.is_empty()) {
            (true, _) => title,
            (false, true) => artist,
            (false, false) => format!("{artist} - {title}"),
        };
        let path = relative_playlist_path(base_dir, local_path);
        out.push_str(&format!("#EXTINF:{seconds},{display}\n{path}\n"));
    }
    out
}
