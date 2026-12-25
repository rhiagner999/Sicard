//! Channel listing and creation endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{validate_channel_name, Channel, CreateChannelRequest, Permissions};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Lists channels in a guild (members only, requires VIEW_CHANNEL).
pub async fn list_channels(
    State(state): State<AppState>,
    Path(guild_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Channel>>, ApiError> {
    let is_member = state
        .repo
        .is_member(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let perms = state
        .repo
        .member_permissions(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::VIEW_CHANNEL) {
        return Err(ApiError::Forbidden("missing VIEW_CHANNEL permission".to_owned()));
    }
    let channels = state
        .repo
        .list_channels(guild_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(channels))
}

/// Creates a text or voice channel in an existing guild (requires MANAGE_CHANNELS).
pub async fn create_channel(
    State(state): State<AppState>,
    Path(guild_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateChannelRequest>,
) -> Result<(StatusCode, Json<Channel>), ApiError> {
    let is_member = state
        .repo
        .is_member(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let perms = state
        .repo
        .member_permissions(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::MANAGE_CHANNELS) {
        return Err(ApiError::Forbidden("missing MANAGE_CHANNELS permission".to_owned()));
    }
    let name = validate_channel_name(&req.name)?;
    let channel = state
        .repo
        .create_channel(guild_id, name, req.kind)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(channel)))
}
