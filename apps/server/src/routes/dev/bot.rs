//! Bot-authenticated REST API.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{validate_message_content, BotInfo, Guild, Message, PostMessageRequest};
use uuid::Uuid;

use crate::{
    auth::BotAuth,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Returns the bot's application, user and guild ids.
pub async fn me(State(state): State<AppState>, bot: BotAuth) -> Result<Json<BotInfo>, ApiError> {
    let user = state
        .repo
        .find_user(bot.bot_user_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let guilds = state
        .repo
        .list_bot_guilds(bot.bot_user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(BotInfo {
        application: bot.application,
        user,
        guilds,
    }))
}

/// Lists the guilds the bot is a member of.
pub async fn guilds(State(state): State<AppState>, bot: BotAuth) -> Result<Json<Vec<Guild>>, ApiError> {
    let ids = state
        .repo
        .list_bot_guilds(bot.bot_user_id)
        .await
        .map_err(api_error_from_repo)?;
    let mut out = Vec::new();
    for id in ids {
        if let Some(guild) = state
            .repo
            .list_guilds(bot.bot_user_id)
            .await
            .map_err(api_error_from_repo)?
            .into_iter()
            .find(|guild| guild.id == id)
        {
            out.push(guild);
        }
    }
    Ok(Json(out))
}

async fn ensure_channel_access(state: &AppState, bot: &BotAuth, channel_id: Uuid) -> Result<Uuid, ApiError> {
    let channel = state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let guilds = state
        .repo
        .list_bot_guilds(bot.bot_user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !guilds.contains(&channel.guild_id) {
        return Err(ApiError::Forbidden("bot is not in this guild".to_owned()));
    }
    Ok(channel.id)
}

/// Lists messages in a channel the bot can see.
pub async fn list_messages(
    State(state): State<AppState>,
    bot: BotAuth,
    Path(channel_id): Path<Uuid>,
) -> Result<Json<Vec<Message>>, ApiError> {
    ensure_channel_access(&state, &bot, channel_id).await?;
    let messages = state
        .repo
        .list_messages(channel_id, 50, None)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(messages))
}

/// Posts a message as the bot.
pub async fn post_message(
    State(state): State<AppState>,
    bot: BotAuth,
    Path(channel_id): Path<Uuid>,
    Json(req): Json<PostMessageRequest>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    ensure_channel_access(&state, &bot, channel_id).await?;
    let content = validate_message_content(&req.content)?;
    let message = state
        .repo
        .insert_message(channel_id, bot.bot_user_id, content, &[])
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(message)))
}

/// Adds the bot to a guild.
pub async fn join_guild(
    State(state): State<AppState>,
    bot: BotAuth,
    Path(guild_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .repo
        .add_bot_to_guild(guild_id, bot.bot_user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
