use crate::dto::BackendEvent;
use crate::phase4_commands::sanitize_free_text;
use crateseek_core::{CoreError, Engine, NewReleaseEvent};
use crateseek_metadata::MetadataService;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::{Mutex, mpsc};

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

pub async fn check_follows_once(
    app: &AppHandle,
    engine: &Arc<Mutex<Engine>>,
    metadata: &MetadataService,
    event_tx: &mpsc::Sender<BackendEvent>,
    now: i64,
) -> Result<Vec<NewReleaseEvent>, CoreError> {
    let events = {
        let mut guard = engine.lock().await;
        guard.check_follows(metadata, now).await?
    };
    if events.is_empty() {
        return Ok(events);
    }
    notify_new_releases(app, &events);
    let batch = events.iter().cloned().map(Into::into).collect();
    let _ = event_tx.send(BackendEvent::follows_new(batch)).await;
    Ok(events)
}

fn notify_new_releases(app: &AppHandle, events: &[NewReleaseEvent]) {
    for event in events {
        let (title, body) = notification_text(event);
        if let Err(error) = app.notification().builder().title(title).body(body).show() {
            tracing::warn!(%error, "notification failed");
        }
    }
}

fn notification_text(event: &NewReleaseEvent) -> (String, String) {
    let release_title = sanitize_free_text(&event.release.title, 120);
    let title = if release_title.is_empty() {
        "New release".to_string()
    } else {
        format!("New release: {release_title}")
    };
    let artist = sanitize_free_text(&event.release.artist, 120);
    let body = if artist.is_empty() {
        sanitize_free_text(&event.follow_name, 120)
    } else {
        artist
    };
    (title, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crateseek_core::{FollowKind, FollowRelease};

    #[test]
    fn notification_text_is_sanitized() {
        let event = NewReleaseEvent {
            follow_id: 1,
            kind: FollowKind::Artist,
            follow_name: "Follow\nName".into(),
            release: FollowRelease {
                id: 2,
                follow_id: 1,
                provider: "deezer".into(),
                provider_id: "9".into(),
                title: "New\tRelease".into(),
                artist: "Artist\u{0007}Name".into(),
                label: None,
                release_date: None,
                release_type: None,
                store_url: None,
                cover_provider: None,
                cover_release_id: None,
                is_new: true,
                first_seen_at: 3,
            },
        };
        let (title, body) = notification_text(&event);
        assert_eq!(title, "New release: NewRelease");
        assert_eq!(body, "ArtistName");
        assert!(!title.contains('\n'));
        assert!(!body.contains('\u{0007}'));
    }

    #[test]
    fn unix_now_is_positive() {
        assert!(unix_now() > 0);
    }
}
