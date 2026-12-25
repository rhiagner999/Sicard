//! Channel permission overwrite and effective-permission endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{
    ChannelOverwrite, ChannelPermissionsResponse, Permissions, UpsertOverwriteRequest,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Ensures the caller is a guild member and has the required permission on the channel.
async fn require_channel_perm(
    state: &AppState,
    channel_id: Uuid,
    user_id: Uuid,
    perm: Permissions,
) -> Result<(), ApiError> {
    let channel = state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let is_member = state
        .repo
        .is_member(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(perm) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    Ok(())
}

/// Returns the caller's effective permissions for a channel.
pub async fn get_permissions(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<ChannelPermissionsResponse>, ApiError> {
    // channel_permissions checks membership and channel existence.
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(ChannelPermissionsResponse {
        permissions: perms.bits(),
    }))
}

/// Lists permission overwrites for a channel (requires VIEW_CHANNEL).
pub async fn list_overwrites(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<ChannelOverwrite>>, ApiError> {
    require_channel_perm(&state, channel_id, user_id, Permissions::VIEW_CHANNEL).await?;
    let overwrites = state
        .repo
        .list_overwrites(channel_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(overwrites))
}

/// Creates or replaces a permission overwrite for a channel (requires MANAGE_CHANNELS).
pub async fn upsert_overwrite(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<UpsertOverwriteRequest>,
) -> Result<Json<ChannelOverwrite>, ApiError> {
    require_channel_perm(&state, channel_id, user_id, Permissions::MANAGE_CHANNELS).await?;

    let has_role = req.role_id.is_some();
    let has_user = req.user_id.is_some();
    if has_role == has_user {
        return Err(ApiError::BadRequest(
            "overwrite must specify exactly one of role_id or user_id".to_owned(),
        ));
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
    require_channel_perm(&state, channel_id, user_id, Permissions::MANAGE_CHANNELS).await?;
    state
        .repo
        .delete_overwrite(channel_id, overwrite_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
