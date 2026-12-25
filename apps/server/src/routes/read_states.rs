//! Channel read-state endpoints.

use axum::{extract::{Path, State}, http::StatusCode, Json};
use sicard_core::{AckRequest, Permissions, ReadState};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Acknowledges the last read message in a guild channel (requires VIEW_CHANNEL).
pub async fn ack(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<AckRequest>,
) -> Result<StatusCode, ApiError> {
    let channel = state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if !state
        .repo
        .is_member(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?
    {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let perms = state
        .repo
        .member_permissions(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::VIEW_CHANNEL) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    let msg = state
        .repo
        .get_message(req.message_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if msg.channel_id != Some(channel_id) {
        return Err(ApiError::NotFound);
    }
    state
        .repo
        .set_last_read(user_id, channel_id, req.message_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lists read states for the authenticated user.
pub async fn list_read_states(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<ReadState>>, ApiError> {
    let states = state
        .repo
        .list_read_states(user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(states))
}
