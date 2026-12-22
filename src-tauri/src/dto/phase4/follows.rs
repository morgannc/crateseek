use crateseek_core::{Follow, FollowRelease, NewReleaseEvent};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FollowDto {
    #[ts(type = "number")]
    pub id: i64,
    pub kind: String,
    pub provider: String,
    pub provider_id: String,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_checked_at: Option<i64>,
    pub has_new: bool,
}

impl From<Follow> for FollowDto {
    fn from(value: Follow) -> Self {
        Self {
            id: value.id,
            kind: value.kind.as_str().to_owned(),
            provider: value.provider,
            provider_id: value.provider_id,
            name: value.name,
            created_at: value.created_at,
            last_checked_at: value.last_checked_at,
            has_new: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FollowReleaseDto {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub follow_id: i64,
    pub provider: String,
    pub provider_id: String,
    pub title: String,
    pub artist: String,
    pub label: Option<String>,
    pub release_date: Option<String>,
    pub release_type: Option<String>,
    pub store_url: Option<String>,
    pub cover_provider: Option<String>,
    pub cover_release_id: Option<String>,
    pub is_new: bool,
    #[ts(type = "number")]
    pub first_seen_at: i64,
}

impl From<FollowRelease> for FollowReleaseDto {
    fn from(value: FollowRelease) -> Self {
        Self {
            id: value.id,
            follow_id: value.follow_id,
            provider: value.provider,
            provider_id: value.provider_id,
            title: value.title,
            artist: value.artist,
            label: value.label,
            release_date: value.release_date,
            release_type: value.release_type,
            store_url: value.store_url,
            cover_provider: value.cover_provider,
            cover_release_id: value.cover_release_id,
            is_new: value.is_new,
            first_seen_at: value.first_seen_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct NewReleaseEventDto {
    #[ts(type = "number")]
    pub follow_id: i64,
    pub kind: String,
    pub follow_name: String,
    pub release: FollowReleaseDto,
}

impl From<NewReleaseEvent> for NewReleaseEventDto {
    fn from(value: NewReleaseEvent) -> Self {
        Self {
            follow_id: value.follow_id,
            kind: value.kind.as_str().to_owned(),
            follow_name: value.follow_name,
            release: value.release.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct FollowProviderDto {
    pub provider: String,
    pub supports_artist: bool,
    pub supports_label: bool,
}

impl From<(String, bool, bool)> for FollowProviderDto {
    fn from((provider, supports_artist, supports_label): (String, bool, bool)) -> Self {
        Self {
            provider,
            supports_artist,
            supports_label,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crateseek_core::FollowKind;

    #[test]
    fn follows_convert_kind_and_events() {
        let follow: FollowDto = Follow {
            id: 4,
            kind: FollowKind::Label,
            provider: "musicbrainz".into(),
            provider_id: "mbid".into(),
            name: "Label".into(),
            created_at: 3,
            last_checked_at: None,
        }
        .into();
        assert_eq!(follow.kind, "label");
        assert!(!follow.has_new);
        let release = FollowRelease {
            id: 5,
            follow_id: 4,
            provider: "musicbrainz".into(),
            provider_id: "rel".into(),
            title: "Record".into(),
            artist: "Artist".into(),
            label: Some("Label".into()),
            release_date: Some("2026-01-01".into()),
            release_type: None,
            store_url: None,
            cover_provider: None,
            cover_release_id: None,
            is_new: true,
            first_seen_at: 6,
        };
        let event: NewReleaseEventDto = NewReleaseEvent {
            follow_id: 4,
            kind: FollowKind::Label,
            follow_name: "Label".into(),
            release: release.clone(),
        }
        .into();
        assert_eq!(event.kind, "label");
        assert_eq!(event.release.title, "Record");
        let release_dto: FollowReleaseDto = release.into();
        assert!(release_dto.is_new);
        let provider: FollowProviderDto = ("musicbrainz".into(), true, true).into();
        assert!(provider.supports_label);
    }
}
