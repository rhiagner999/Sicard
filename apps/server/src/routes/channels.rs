//! Channel listing and creation endpoints.

use axum::{extract::{Path, State}, http::StatusCode, Json};
use sicard_core::{validate_channel_name, Channel, CreateChannelRequest};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Lists channels in a guild.
pub async fn list_channels(
    State(state): State<AppState>,
    Path(guild_id): Path<Uuid>,
    _current: CurrentUser,
) -> Result<Json<Vec<Channel>>, ApiError> {
    let channels = state
        .repo
        .list_channels(guild_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(channels))
}

/// Creates a text or voice channel in an existing guild.
pub async fn create_channel(
    State(state): State<AppState>,
    Path(guild_id): Path<Uuid>,
    _current: CurrentUser,
    Json(req): Json<CreateChannelRequest>,
) -> Result<(StatusCode, Json<Channel>), ApiError> {
    let name = validate_channel_name(&req.name)?;
    let channel = state
        .repo
        .create_channel(guild_id, name, req.kind)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(channel)))
}
