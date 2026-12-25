//! Guild listing and creation endpoints.

use axum::{extract::State, http::StatusCode, Json};
use sicard_core::{validate_guild_name, ChannelKind, CreateGuildRequest, Guild};

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Lists guilds the current user owns or belongs to.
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

/// Creates a guild owned by the current user and a default `#general` text channel.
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

    if let Err(err) = state
        .repo
        .create_channel(guild.id, "general".to_owned(), ChannelKind::Text)
        .await
    {
        tracing::warn!(error = %err, guild_id = %guild.id, "failed to create default #general channel");
    }

    Ok((StatusCode::CREATED, Json(guild)))
}
