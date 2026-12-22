use crateseek_core::{NewPlaylistItem, Playlist, PlaylistItem};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct PlaylistItemDto {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub playlist_id: i64,
    #[ts(type = "number")]
    pub position: i64,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub local_path: Option<String>,
    pub remote_username: Option<String>,
    pub remote_path: Option<String>,
    pub provider: Option<String>,
    pub provider_id: Option<String>,
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    #[ts(type = "number")]
    pub created_at: i64,
}

impl From<PlaylistItem> for PlaylistItemDto {
    fn from(value: PlaylistItem) -> Self {
        Self {
            id: value.id,
            playlist_id: value.playlist_id,
            position: value.position,
            title: value.title,
            artist: value.artist,
            album: value.album,
            local_path: value.local_path,
            remote_username: value.remote_username,
            remote_path: value.remote_path,
            provider: value.provider,
            provider_id: value.provider_id,
            duration_ms: value.duration_ms,
            created_at: value.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct PlaylistDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number")]
    pub updated_at: i64,
    pub items: Vec<PlaylistItemDto>,
}

impl From<Playlist> for PlaylistDto {
    fn from(value: Playlist) -> Self {
        Self {
            id: value.id,
            name: value.name,
            created_at: value.created_at,
            updated_at: value.updated_at,
            items: value.items.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct PlaylistItemInput {
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub local_path: Option<String>,
    pub remote_username: Option<String>,
    pub remote_path: Option<String>,
    pub provider: Option<String>,
    pub provider_id: Option<String>,
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
}

impl From<PlaylistItemInput> for NewPlaylistItem {
    fn from(value: PlaylistItemInput) -> Self {
        Self {
            title: value.title,
            artist: value.artist,
            album: value.album,
            local_path: value.local_path,
            remote_username: value.remote_username,
            remote_path: value.remote_path,
            provider: value.provider,
            provider_id: value.provider_id,
            duration_ms: value.duration_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_converts_items() {
        let playlist = Playlist {
            id: 1,
            name: "Mix".into(),
            created_at: 10,
            updated_at: 20,
            items: vec![PlaylistItem {
                id: 3,
                playlist_id: 1,
                position: 0,
                title: "Song".into(),
                artist: Some("Artist".into()),
                album: None,
                local_path: Some("/music/song.mp3".into()),
                remote_username: None,
                remote_path: None,
                provider: None,
                provider_id: None,
                duration_ms: Some(1234),
                created_at: 10,
            }],
        };
        let dto: PlaylistDto = playlist.into();
        assert_eq!(dto.id, 1);
        assert_eq!(dto.items.len(), 1);
        assert_eq!(dto.items[0].duration_ms, Some(1234));
        assert_eq!(dto.items[0].artist.as_deref(), Some("Artist"));
    }

    #[test]
    fn playlist_input_converts_to_core_item() {
        let input = PlaylistItemInput {
            title: "Song".into(),
            artist: Some("Artist".into()),
            local_path: Some("/music/song.mp3".into()),
            duration_ms: Some(1000),
            ..PlaylistItemInput::default()
        };
        let item: NewPlaylistItem = input.into();
        assert_eq!(item.title, "Song");
        assert_eq!(item.local_path.as_deref(), Some("/music/song.mp3"));
        assert_eq!(item.duration_ms, Some(1000));
    }
}
