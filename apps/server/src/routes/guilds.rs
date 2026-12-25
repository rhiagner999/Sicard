//! Guild listing and creation endpoints.

use axum::{extract::State, http::StatusCode, Json};
use sicard_core::{validate_guild_name, CreateGuildRequest, Guild};

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Lists guilds the current user belongs to.
pub async fn list_guilds(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Guild>>, ApiError> {
    let guilds = state
        .repo
        .list_guilds(user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(guilds))
}

/// Creates a guild owned by the current user. The repo seeds roles, owner membership, and #general.
pub async fn create_guild(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateGuildRequest>,
) -> Result<(StatusCode, Json<Guild>), ApiError> {
    let name = validate_guild_name(&req.name)?;
    let guild = state
        .repo
        .create_guild(name, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(guild)))
}
