use crate::db::{Database, SharedFileRow, now_seconds};
use crate::error::CoreError;
use crate::share::ShareIndex;
use crateseek_audio::probe_audio;
use crateseek_protocol::{FileAttribute, ShareFolder, SharedFile};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanReport {
    pub total: usize,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub unchanged: usize,
}

struct ScannedEntry {
    path: String,
    local_path: String,
    folder: String,
    size: i64,
    mtime: i64,
    format: Option<String>,
    bitrate: Option<u32>,
    duration: Option<u64>,
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
}

pub async fn scan_shares(db: &Database, folders: &[PathBuf]) -> Result<ScanReport, CoreError> {
    let existing_rows = db.list_shared_files().await?;
    let existing: HashMap<String, SharedFileRow> = existing_rows
        .iter()
        .cloned()
        .map(|row| (row.path.clone(), row))
        .collect();
    let roots = folders.to_vec();
    let existing_for_scan = existing.clone();
    let scanned =
        tokio::task::spawn_blocking(move || scan_filesystem(&roots, &existing_for_scan)).await??;

    let scanned_paths: HashSet<&str> = scanned.iter().map(|entry| entry.path.as_str()).collect();
    let removed: Vec<String> = existing
        .keys()
        .filter(|path| !scanned_paths.contains(path.as_str()))
        .cloned()
        .collect();
    let now = now_seconds();
    let mut upserts = Vec::new();
    let mut added = 0;
    let mut updated = 0;
    let mut unchanged = 0;
    for entry in &scanned {
        match existing.get(&entry.path) {
            Some(old) if old.size == entry.size && old.mtime == entry.mtime => {
                unchanged += 1;
                if old.local_path != entry.local_path {
                    upserts.push(SharedFileRow {
                        path: entry.path.clone(),
                        local_path: entry.local_path.clone(),
                        folder: entry.folder.clone(),
                        size: entry.size,
                        mtime: entry.mtime,
                        format: entry.format.clone(),
                        bitrate: entry.bitrate,
                        duration: entry.duration,
                        title: entry.title.clone(),
                        artist: entry.artist.clone(),
                        album: entry.album.clone(),
                        updated_at: now,
                    });
                }
            }
            Some(_) => {
                updated += 1;
                upserts.push(row_from_entry(entry, now));
            }
            None => {
                added += 1;
                upserts.push(row_from_entry(entry, now));
            }
        }
    }
    if !upserts.is_empty() {
        db.upsert_shared_files(&upserts).await?;
    }
    if !removed.is_empty() {
        db.delete_shared_files(&removed).await?;
    }
    Ok(ScanReport {
        total: scanned.len(),
        added,
        updated,
        removed: removed.len(),
        unchanged,
    })
}

fn row_from_entry(entry: &ScannedEntry, now: i64) -> SharedFileRow {
    SharedFileRow {
        path: entry.path.clone(),
        local_path: entry.local_path.clone(),
        folder: entry.folder.clone(),
        size: entry.size,
        mtime: entry.mtime,
        format: entry.format.clone(),
        bitrate: entry.bitrate,
        duration: entry.duration,
        title: entry.title.clone(),
        artist: entry.artist.clone(),
        album: entry.album.clone(),
        updated_at: now,
    }
}

fn scan_filesystem(
    roots: &[PathBuf],
    existing: &HashMap<String, SharedFileRow>,
) -> Result<Vec<ScannedEntry>, CoreError> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for root in roots {
        let Ok(root_meta) = std::fs::metadata(root) else {
            continue;
        };
        if !root_meta.is_dir() {
            continue;
        }
        let root_name = sanitize_component(
            &root
                .file_name()
                .filter(|name| !name.is_empty())
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "share".to_owned()),
        );
        for entry in WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| !entry.file_type().is_symlink())
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let Some(file_name) = entry.file_name().to_str() else {
                continue;
            };
            if !is_shareable_file_name(file_name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let Ok(relative) = entry.path().strip_prefix(root) else {
                continue;
            };
            let components: Vec<String> = relative
                .components()
                .map(|component| sanitize_component(&component.as_os_str().to_string_lossy()))
                .filter(|component| !component.is_empty())
                .collect();
            if components.is_empty() {
                continue;
            }
            let mut folder_parts = vec![root_name.clone()];
            folder_parts.extend(components[..components.len() - 1].iter().cloned());
            let folder = folder_parts.join("\\");
            let path = format!("{}\\{}", folder, components[components.len() - 1]);
            if !seen.insert(path.clone()) {
                continue;
            }
            let size = i64::try_from(meta.len()).unwrap_or(i64::MAX);
            let mtime = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs() as i64)
                .unwrap_or(0);
            let local_path = entry.path().to_string_lossy().to_string();
            if let Some(old) = existing.get(&path)
                && old.size == size
                && old.mtime == mtime
            {
                entries.push(ScannedEntry {
                    path,
                    local_path,
                    folder,
                    size,
                    mtime,
                    format: old.format.clone(),
                    bitrate: old.bitrate,
                    duration: old.duration,
                    title: old.title.clone(),
                    artist: old.artist.clone(),
                    album: old.album.clone(),
                });
                continue;
            }
            let metadata = if crateseek_audio::is_audio_path(entry.path()) {
                probe_audio(entry.path())
            } else {
                crateseek_audio::AudioMetadata {
                    format: entry
                        .path()
                        .extension()
                        .and_then(|ext| ext.to_str())
                        .map(str::to_ascii_lowercase),
                    ..Default::default()
                }
            };
            entries.push(ScannedEntry {
                path,
                local_path,
                folder,
                size,
                mtime,
                format: metadata.format,
                bitrate: metadata.bitrate_kbps,
                duration: metadata.duration_ms.map(|ms| ms / 1000),
                title: metadata.title,
                artist: metadata.artist,
                album: metadata.album,
            });
        }
    }
    Ok(entries)
}

pub fn is_shareable_file_name(name: &str) -> bool {
    if name.starts_with('.') || name.contains(':') {
        return false;
    }
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "desktop.ini" | "thumbs.db"
    )
}

pub(crate) fn is_analyzable_path(path: &str) -> bool {
    let path = Path::new(path);
    let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    if extension.eq_ignore_ascii_case("part") || !crateseek_audio::is_audio_extension(extension) {
        return false;
    }
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(is_shareable_file_name)
}

pub fn sanitize_component(value: &str) -> String {
    value
        .chars()
        .map(|c| match c {
            '\\' | '/' | '\0' => '_',
            _ => c,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn path_components(requested: &str) -> Option<Vec<&str>> {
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
        return None;
    }
    Some(parts)
}

pub fn normalize_virtual_path(requested: &str) -> Option<String> {
    let parts = path_components(requested)?;
    Some(parts.join("\\"))
}

pub fn build_share_folders(rows: &[SharedFileRow]) -> Vec<ShareFolder> {
    let mut grouped: BTreeMap<String, Vec<SharedFile>> = BTreeMap::new();
    for row in rows {
        let attributes = file_attributes(row);
        grouped
            .entry(row.folder.clone())
            .or_default()
            .push(SharedFile {
                path: row.path.clone(),
                size: u64::try_from(row.size).unwrap_or(0),
                extension: String::new(),
                attributes,
            });
    }
    grouped
        .into_iter()
        .map(|(path, mut files)| {
            files.sort_by(|a, b| a.path.cmp(&b.path));
            ShareFolder { path, files }
        })
        .collect()
}

fn file_attributes(row: &SharedFileRow) -> Vec<FileAttribute> {
    let mut attributes = Vec::new();
    if let Some(bitrate) = row.bitrate {
        attributes.push(FileAttribute {
            code: 0,
            value: bitrate,
        });
    }
    if let Some(duration) = row.duration {
        attributes.push(FileAttribute {
            code: 1,
            value: u32::try_from(duration).unwrap_or(u32::MAX),
        });
    }
    attributes
}

pub fn share_index_from_rows(rows: &[SharedFileRow]) -> ShareIndex {
    ShareIndex::new(build_share_folders(rows))
}

pub fn find_shared_file<'a>(
    rows: &'a [SharedFileRow],
    requested: &str,
) -> Option<&'a SharedFileRow> {
    let normalized = normalize_virtual_path(requested)?;
    rows.iter().find(|row| row.path == normalized)
}

pub fn folder_contents(rows: &[SharedFileRow], folder: &str) -> Vec<ShareFolder> {
    let Some(normalized) = normalize_virtual_path(folder) else {
        return Vec::new();
    };
    build_share_folders(rows)
        .into_iter()
        .filter(|entry| {
            entry.path == normalized || entry.path.starts_with(&format!("{normalized}\\"))
        })
        .collect()
}

pub fn safe_download_name(remote_path: &str) -> String {
    let basename = remote_path.rsplit(['/', '\\']).next().unwrap_or("download");
    let cleaned: String = basename
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_owned();
    if trimmed.is_empty() {
        "download".to_owned()
    } else {
        trimmed
    }
}
