use crateseek_core::{
    Database, NewPlaylistItem, PlaylistItem, PlaylistManager, SharedFileRow, render_m3u8,
};
use std::io::Write;

fn write_wav(path: &std::path::Path, samples: u32, sample_rate: u32) {
    let data_len = samples * 2;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("dir");
    }
    let mut file = std::fs::File::create(path).expect("wav");
    file.write_all(b"RIFF").expect("riff");
    file.write_all(&(36 + data_len).to_le_bytes())
        .expect("size");
    file.write_all(b"WAVEfmt ").expect("wave");
    file.write_all(&16u32.to_le_bytes()).expect("fmt size");
    file.write_all(&1u16.to_le_bytes()).expect("pcm");
    file.write_all(&1u16.to_le_bytes()).expect("mono");
    file.write_all(&sample_rate.to_le_bytes()).expect("rate");
    file.write_all(&(sample_rate * 2).to_le_bytes())
        .expect("byte rate");
    file.write_all(&2u16.to_le_bytes()).expect("align");
    file.write_all(&16u16.to_le_bytes()).expect("bits");
    file.write_all(b"data").expect("data");
    file.write_all(&data_len.to_le_bytes()).expect("data len");
    file.write_all(&vec![0u8; data_len as usize])
        .expect("samples");
}

#[tokio::test]
async fn playlist_crud_reorder_and_remove() {
    let db = Database::in_memory().await.expect("db");
    let manager = PlaylistManager::new(db);
    let first = manager.create("Road Trip").await.expect("create");
    let second = manager.create("Focus").await.expect("create 2");
    assert_eq!(manager.list().await.expect("list").len(), 2);
    let renamed = manager
        .rename(first.id, "Night Drive")
        .await
        .expect("rename");
    assert_eq!(renamed.name, "Night Drive");
    let a = manager
        .add_item(
            first.id,
            &NewPlaylistItem {
                title: "A".to_string(),
                artist: Some("Artist".to_string()),
                duration_ms: Some(1000),
                ..Default::default()
            },
        )
        .await
        .expect("a");
    let b = manager
        .add_item(
            first.id,
            &NewPlaylistItem {
                title: "B".to_string(),
                ..Default::default()
            },
        )
        .await
        .expect("b");
    let c = manager
        .add_item(
            first.id,
            &NewPlaylistItem {
                title: "C".to_string(),
                ..Default::default()
            },
        )
        .await
        .expect("c");
    assert_eq!(
        manager
            .items(first.id)
            .await
            .expect("items")
            .iter()
            .map(|item| item.id)
            .collect::<Vec<_>>(),
        [a.id, b.id, c.id]
    );
    manager
        .reorder(first.id, &[c.id, a.id, b.id])
        .await
        .expect("reorder");
    let items = manager.items(first.id).await.expect("reordered");
    assert_eq!(
        items
            .iter()
            .map(|item| (item.id, item.position))
            .collect::<Vec<_>>(),
        [(c.id, 0), (a.id, 1), (b.id, 2)]
    );
    let bad = manager
        .reorder(first.id, &[c.id, a.id])
        .await
        .expect_err("mismatch");
    assert!(matches!(bad, crateseek_core::CoreError::InvalidInput(_)));
    assert!(manager.remove_item(a.id).await.expect("remove"));
    let remaining = manager.items(first.id).await.expect("remaining");
    assert_eq!(
        remaining
            .iter()
            .map(|item| (item.id, item.position))
            .collect::<Vec<_>>(),
        [(c.id, 0), (b.id, 1)]
    );
    assert!(manager.get(second.id).await.expect("get").is_some());
    assert!(manager.delete(second.id).await.expect("delete"));
    assert!(manager.get(second.id).await.expect("gone").is_none());
}

#[tokio::test]
async fn playlist_adds_probed_local_shared_and_downloaded_files() {
    let temp = tempfile::tempdir().expect("temp");
    let audio = temp.path().join("My Track.wav");
    write_wav(&audio, 8000, 8000);
    let db = Database::in_memory().await.expect("db");
    let manager = PlaylistManager::new(db);
    let playlist = manager.create("Files").await.expect("playlist");
    let local = manager
        .add_local_file(playlist.id, &audio)
        .await
        .expect("local");
    assert_eq!(local.title, "My Track");
    assert_eq!(local.duration_ms, Some(1000));
    assert_eq!(local.local_path.as_deref(), audio.to_str());
    let shared = SharedFileRow {
        path: "Shares\\My Track.wav".to_string(),
        local_path: audio.to_string_lossy().to_string(),
        folder: "Shares".to_string(),
        size: 100,
        mtime: 1,
        format: Some("wav".to_string()),
        bitrate: None,
        duration: Some(1),
        title: Some("Shared Override".to_string()),
        artist: Some("Shared Artist".to_string()),
        album: None,
        updated_at: 1,
    };
    let from_share = manager
        .add_shared_file(playlist.id, &shared)
        .await
        .expect("shared");
    assert_eq!(from_share.title, "Shared Override");
    assert_eq!(from_share.artist.as_deref(), Some("Shared Artist"));
    assert_eq!(from_share.duration_ms, Some(1000));
    let download = manager
        .add_completed_download(playlist.id, "bob", "Music\\Other - Remote Song.wav", &audio)
        .await
        .expect("download");
    assert_eq!(download.remote_username.as_deref(), Some("bob"));
    assert_eq!(
        download.remote_path.as_deref(),
        Some("Music\\Other - Remote Song.wav")
    );
    assert_eq!(download.local_path.as_deref(), audio.to_str());
}

fn item(
    id: i64,
    title: &str,
    artist: Option<&str>,
    local: Option<&str>,
    ms: Option<u64>,
) -> PlaylistItem {
    PlaylistItem {
        id,
        playlist_id: 1,
        position: id - 1,
        title: title.to_string(),
        artist: artist.map(str::to_string),
        album: None,
        local_path: local.map(str::to_string),
        remote_username: None,
        remote_path: None,
        provider: None,
        provider_id: None,
        duration_ms: ms,
        created_at: 0,
    }
}

#[test]
fn m3u8_export_relative_paths_entries_durations_and_sanitization() {
    let base = std::path::Path::new("/music/playlists");
    let items = vec![
        item(
            1,
            "One More\nTime",
            Some("Daft\r\nPunk"),
            Some("/music/library/Artist/Album/01 - One More Time.mp3"),
            Some(320_400),
        ),
        item(
            2,
            "Local Track",
            None,
            Some("/music/playlists/local.flac"),
            None,
        ),
        item(3, "Remote Only", Some("Peer"), None, Some(120_000)),
        item(
            4,
            "Up Dir",
            Some("Artist"),
            Some("/other/two.mp3"),
            Some(65_000),
        ),
        item(
            5,
            "Path\nBreak",
            Some("Artist"),
            Some("/music/playlists/sub/three\\four.mp3"),
            Some(1_000),
        ),
    ];
    let m3u = render_m3u8(&items, base);
    let expected = "#EXTM3U\n\
#EXTINF:320,Daft Punk - One More Time\n\
../library/Artist/Album/01 - One More Time.mp3\n\
#EXTINF:0,Local Track\n\
local.flac\n\
#EXTINF:65,Artist - Up Dir\n\
../../other/two.mp3\n\
#EXTINF:1,Artist - Path Break\n\
sub/three/four.mp3\n";
    assert_eq!(m3u, expected);
    assert!(!m3u.contains("Remote Only"));
    assert!(!m3u.contains('\r'));
}
