//! Channel listing and creation endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{
    validate_channel_name, Channel, ChannelOverwrite, CreateChannelRequest, Permissions,
    UpsertOverwriteRequest,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Lists channels in a guild (members only). Channels hidden by overwrites are omitted.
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
    let channels = state
        .repo
        .list_channels(guild_id)
        .await
        .map_err(api_error_from_repo)?;
    let mut visible = Vec::new();
    for channel in channels {
        let perms = state
            .repo
            .channel_permissions(channel.id, user_id)
            .await
            .map_err(api_error_from_repo)?;
        if perms.contains(Permissions::VIEW_CHANNEL) {
            visible.push(channel);
        }
    }
    Ok(Json(visible))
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

/// Returns the caller's effective permissions for a channel.
pub async fn channel_permissions(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<sicard_core::ChannelPermissionsResponse>, ApiError> {
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(sicard_core::ChannelPermissionsResponse {
        permissions: perms.bits(),
    }))
}

/// Creates or updates a permission overwrite on a channel (requires MANAGE_CHANNELS).
pub async fn upsert_overwrite(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<UpsertOverwriteRequest>,
) -> Result<Json<ChannelOverwrite>, ApiError> {
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::MANAGE_CHANNELS) {
        return Err(ApiError::Forbidden("missing MANAGE_CHANNELS permission".to_owned()));
    }
    match (req.role_id, req.user_id) {
        (Some(_), Some(_)) | (None, None) => {
            return Err(ApiError::BadRequest(
                "exactly one of role_id or user_id must be set".to_owned(),
            ));
        }
        _ => {}
    }
    let overwrite = state
        .repo
        .upsert_overwrite(
            channel_id,
            req.role_id,
            req.user_id,
            Permissions::from_bits(req.allow),
            Permissions::from_bits(req.deny),
        )
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(overwrite))
}

/// Deletes a permission overwrite from a channel (requires MANAGE_CHANNELS).
pub async fn delete_overwrite(
    State(state): State<AppState>,
    Path((channel_id, overwrite_id)): Path<(Uuid, Uuid)>,
    CurrentUser(user_id): CurrentUser,
) -> Result<StatusCode, ApiError> {
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::MANAGE_CHANNELS) {
        return Err(ApiError::Forbidden("missing MANAGE_CHANNELS permission".to_owned()));
    }
    state
        .repo
        .delete_overwrite(channel_id, overwrite_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
