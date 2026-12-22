use super::{
    MAX_NAME_CHARS, MAX_PROVIDER_CHARS, MAX_PROVIDER_ID_CHARS, clean_optional_text, map_core_error,
    validate_id, validate_name,
};
use crate::dto::{FollowDto, FollowProviderDto, FollowReleaseDto, NewReleaseEventDto};
use crate::{AppError, AppState};
use crateseek_core::FollowKind;
use tauri::{AppHandle, State};

#[tauri::command]
pub async fn list_follows(state: State<'_, AppState>) -> Result<Vec<FollowDto>, AppError> {
    let engine = state.engine.lock().await;
    let follows = engine.follows().list().await.map_err(map_core_error)?;
    let mut result = Vec::with_capacity(follows.len());
    for follow in follows {
        let has_new = engine
            .follows()
            .has_new(follow.id)
            .await
            .map_err(map_core_error)?;
        let mut dto: FollowDto = follow.into();
        dto.has_new = has_new;
        result.push(dto);
    }
    Ok(result)
}

#[tauri::command]
pub async fn add_follow(
    state: State<'_, AppState>,
    kind: String,
    provider: String,
    provider_id: String,
    name: String,
) -> Result<FollowDto, AppError> {
    let parsed_kind = FollowKind::parse(&kind)
        .ok_or_else(|| AppError::new("INVALID_INPUT", "invalid follow kind"))?;
    let provider = validate_name(&provider, "follow provider")?;
    if provider.chars().count() > MAX_PROVIDER_CHARS {
        return Err(AppError::new("INVALID_INPUT", "invalid follow provider"));
    }
    let provider_id_text = provider_id.trim();
    if provider_id_text.is_empty()
        || provider_id_text.chars().count() > MAX_PROVIDER_ID_CHARS
        || provider_id_text.chars().any(char::is_control)
    {
        return Err(AppError::new("INVALID_INPUT", "invalid follow provider id"));
    }
    let name = clean_optional_text(Some(name), MAX_NAME_CHARS, "follow name")?;
    if !state
        .metadata
        .supports_follow(parsed_kind.as_str(), &provider)
    {
        return Err(AppError::new(
            "INVALID_INPUT",
            "follow provider does not support this kind",
        ));
    }
    let engine = state.engine.lock().await;
    let follow = engine
        .follows()
        .add(
            parsed_kind,
            &provider,
            provider_id_text,
            name.as_deref().unwrap_or(""),
        )
        .await
        .map_err(map_core_error)?;
    Ok(follow.into())
}

#[tauri::command]
pub async fn remove_follow(state: State<'_, AppState>, id: i64) -> Result<bool, AppError> {
    let id = validate_id(id, "follow")?;
    let engine = state.engine.lock().await;
    engine.follows().remove(id).await.map_err(map_core_error)
}

#[tauri::command]
pub async fn list_follow_releases(
    state: State<'_, AppState>,
    follow_id: i64,
) -> Result<Vec<FollowReleaseDto>, AppError> {
    let follow_id = validate_id(follow_id, "follow")?;
    let engine = state.engine.lock().await;
    if engine
        .follows()
        .get(follow_id)
        .await
        .map_err(map_core_error)?
        .is_none()
    {
        return Err(AppError::new("NOT_FOUND", "follow not found"));
    }
    let releases = engine
        .follows()
        .list_releases(follow_id)
        .await
        .map_err(map_core_error)?;
    Ok(releases.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn mark_follow_seen(state: State<'_, AppState>, follow_id: i64) -> Result<u64, AppError> {
    let follow_id = validate_id(follow_id, "follow")?;
    let engine = state.engine.lock().await;
    if engine
        .follows()
        .get(follow_id)
        .await
        .map_err(map_core_error)?
        .is_none()
    {
        return Err(AppError::new("NOT_FOUND", "follow not found"));
    }
    engine
        .follows()
        .mark_new_seen(follow_id)
        .await
        .map_err(map_core_error)
}

#[tauri::command]
pub async fn mark_all_follows_seen(state: State<'_, AppState>) -> Result<u64, AppError> {
    let engine = state.engine.lock().await;
    let follows = engine.follows().list().await.map_err(map_core_error)?;
    let mut total = 0_u64;
    for follow in follows {
        total = total.saturating_add(
            engine
                .follows()
                .mark_new_seen(follow.id)
                .await
                .map_err(map_core_error)?,
        );
    }
    Ok(total)
}

#[tauri::command]
pub fn follow_providers(state: State<'_, AppState>) -> Vec<FollowProviderDto> {
    state
        .metadata
        .follow_providers()
        .into_iter()
        .map(Into::into)
        .collect()
}

#[tauri::command]
pub async fn check_follows(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<NewReleaseEventDto>, AppError> {
    let events = crate::follows_runner::check_follows_once(
        &app,
        &state.engine,
        &state.metadata,
        &state.event_tx,
        crate::follows_runner::unix_now(),
    )
    .await
    .map_err(map_core_error)?;
    Ok(events.into_iter().map(Into::into).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_follow_kind() {
        assert!(FollowKind::parse("bogus").is_none());
        assert!(FollowKind::parse("artist").is_some());
        assert!(FollowKind::parse("label").is_some());
        let long = "a".repeat(MAX_NAME_CHARS + 1);
        assert!(clean_optional_text(Some(long), MAX_NAME_CHARS, "name").is_err());
    }
}
