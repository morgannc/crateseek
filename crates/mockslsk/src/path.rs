use crateseek_protocol::{ShareFolder, SharedFile};
use std::collections::HashMap;
use std::path::PathBuf;

pub(crate) fn normalize_virtual_path(requested: &str) -> Option<String> {
    if requested.is_empty() || requested.contains('\0') {
        return None;
    }
    if requested.starts_with('/') || requested.starts_with('\\') || requested.contains(':') {
        return None;
    }
    let mut parts = Vec::new();
    for part in requested.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        parts.push(part);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\\"))
    }
}

pub(crate) fn full_virtual_path(folder: &str, file: &str) -> Option<String> {
    let folder = normalize_virtual_path(folder)?;
    let file = normalize_virtual_path(file)?;
    normalize_virtual_path(&format!("{folder}\\{file}"))
}

pub(crate) fn normalize_folders(folders: &[ShareFolder]) -> Vec<ShareFolder> {
    folders
        .iter()
        .filter_map(|folder| {
            let path = normalize_virtual_path(&folder.path)?;
            let files = folder
                .files
                .iter()
                .filter_map(|file| {
                    let path = full_virtual_path(&folder.path, &file.path)?;
                    let mut normalized = file.clone();
                    normalized.path = path;
                    Some(normalized)
                })
                .collect();
            Some(ShareFolder { path, files })
        })
        .collect()
}

pub(crate) fn find_file_source(
    file_sources: &HashMap<String, PathBuf>,
    virtual_path: &str,
) -> Option<PathBuf> {
    let requested = normalize_virtual_path(virtual_path)?;
    file_sources.iter().find_map(|(key, source)| {
        (normalize_virtual_path(key).as_deref() == Some(requested.as_str())).then(|| source.clone())
    })
}

pub(crate) fn find_shared_file<'a>(
    folders: &'a [ShareFolder],
    path: &str,
) -> Option<(&'a SharedFile, String)> {
    let requested = normalize_virtual_path(path)?;
    for folder in folders {
        for file in &folder.files {
            if let Some(full) = full_virtual_path(&folder.path, &file.path)
                && full == requested
            {
                return Some((file, full));
            }
        }
    }
    None
}
