use crate::db::SharedFileRow;
use crate::error::CoreError;
use crate::playlists::{NewPlaylistItem, PlaylistItem, PlaylistManager};
use crateseek_audio::probe_audio;
use std::path::Path;

fn clean_owned(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

fn stem_title(path: &Path) -> String {
    path.file_stem()
        .or_else(|| path.file_name())
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or("Unknown")
        .to_string()
}

fn probe_item(path: &Path) -> (String, Option<String>, Option<String>, Option<u64>, String) {
    let metadata = probe_audio(path);
    let title = clean_owned(metadata.title).unwrap_or_else(|| stem_title(path));
    let artist = clean_owned(metadata.artist);
    let album = clean_owned(metadata.album);
    let local_path = path.to_string_lossy().into_owned();
    (title, artist, album, metadata.duration_ms, local_path)
}

impl PlaylistManager {
    pub async fn add_local_file(
        &self,
        playlist_id: i64,
        path: &Path,
    ) -> Result<PlaylistItem, CoreError> {
        let (title, artist, album, duration_ms, local_path) = probe_item(path);
        self.add_item(
            playlist_id,
            &NewPlaylistItem {
                title,
                artist,
                album,
                local_path: Some(local_path),
                duration_ms,
                ..Default::default()
            },
        )
        .await
    }

    pub async fn add_shared_file(
        &self,
        playlist_id: i64,
        file: &SharedFileRow,
    ) -> Result<PlaylistItem, CoreError> {
        let path = Path::new(&file.local_path);
        let metadata = probe_audio(path);
        let title = clean_owned(metadata.title)
            .or_else(|| clean_owned(file.title.clone()))
            .unwrap_or_else(|| stem_title(path));
        let artist = clean_owned(metadata.artist).or_else(|| clean_owned(file.artist.clone()));
        let album = clean_owned(metadata.album).or_else(|| clean_owned(file.album.clone()));
        let duration_ms = metadata
            .duration_ms
            .or_else(|| file.duration.map(|secs| secs.saturating_mul(1000)));
        self.add_item(
            playlist_id,
            &NewPlaylistItem {
                title,
                artist,
                album,
                local_path: Some(file.local_path.clone()),
                duration_ms,
                ..Default::default()
            },
        )
        .await
    }

    pub async fn add_completed_download(
        &self,
        playlist_id: i64,
        username: &str,
        remote_path: &str,
        local_path: &Path,
    ) -> Result<PlaylistItem, CoreError> {
        let (title, artist, album, duration_ms, local) = probe_item(local_path);
        let parsed = crateseek_metadata::parse_filename(remote_path);
        let title = if title == "Unknown" {
            clean_owned(Some(parsed.title)).unwrap_or(title)
        } else {
            title
        };
        let artist = artist.or_else(|| clean_owned(parsed.artist));
        self.add_item(
            playlist_id,
            &NewPlaylistItem {
                title,
                artist,
                album,
                local_path: Some(local),
                remote_username: Some(username.to_string()),
                remote_path: Some(remote_path.to_string()),
                duration_ms,
                ..Default::default()
            },
        )
        .await
    }
}
