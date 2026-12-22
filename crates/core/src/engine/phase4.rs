use super::*;
use crate::follows::NewReleaseEvent;
use crateseek_metadata::MetadataService;

impl Engine {
    pub fn playlists(&self) -> &PlaylistManager {
        &self.playlists
    }

    pub fn wishlist(&self) -> &WishlistManager {
        &self.wishlist
    }

    pub fn follows(&self) -> &FollowManager {
        &self.follows
    }

    pub async fn check_follows(
        &mut self,
        metadata: &MetadataService,
        now: i64,
    ) -> Result<Vec<NewReleaseEvent>, CoreError> {
        let due = self.follows.list_due(now).await?;
        let mut events = Vec::new();
        for follow in due {
            match metadata
                .releases_for_follow(follow.kind.as_str(), &follow.provider, &follow.provider_id)
                .await
            {
                Ok(releases) => {
                    let new_rows = self
                        .follows
                        .process_follow_releases(follow.id, &releases, now)
                        .await?;
                    events.extend(new_rows.into_iter().map(|release| NewReleaseEvent {
                        follow_id: follow.id,
                        kind: follow.kind,
                        follow_name: follow.name.clone(),
                        release,
                    }));
                }
                Err(error) => {
                    tracing::warn!(
                        follow_id = follow.id,
                        provider = %follow.provider,
                        %error,
                        "follow check failed"
                    );
                }
            }
        }
        Ok(events)
    }
}
