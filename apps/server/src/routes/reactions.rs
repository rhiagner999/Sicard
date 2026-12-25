//! Reaction endpoints for channel messages.

use axum::{extract::{Path, State}, http::StatusCode};
use sicard_core::{validate_emoji, Permissions};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::{AppState, GatewayEvent},
};

async fn require_view_channel(
    state: &AppState,
    channel_id: Uuid,
    user_id: Uuid,
) -> Result<(), ApiError> {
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
    Ok(())
}

async fn reaction_count(
    state: &AppState,
    message_id: Uuid,
    emoji: &str,
    user_id: Uuid,
) -> Result<i64, ApiError> {
    let reactions = state
        .repo
        .list_reactions(&[message_id], user_id)
        .await
        .map_err(api_error_from_repo)?;
    let count = reactions
        .get(&message_id)
        .and_then(|list| list.iter().find(|r| r.emoji == emoji))
        .map(|r| r.count)
        .unwrap_or(0);
    Ok(count)
}

/// Adds a reaction to a message and broadcasts the updated count.
pub async fn add_reaction(
    State(state): State<AppState>,
    Path((channel_id, message_id, emoji)): Path<(Uuid, Uuid, String)>,
    CurrentUser(user_id): CurrentUser,
) -> Result<StatusCode, ApiError> {
    let emoji = validate_emoji(&emoji)?;
    require_view_channel(&state, channel_id, user_id).await?;
    let message = state
        .repo
        .get_message(message_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if message.channel_id != Some(channel_id) {
        return Err(ApiError::NotFound);
    }
    state
        .repo
        .add_reaction(message_id, user_id, &emoji)
        .await
        .map_err(api_error_from_repo)?;
    let count = reaction_count(&state, message_id, &emoji, user_id).await?;
    let _ = state.events.send(GatewayEvent::Reaction {
        message_id,
        emoji,
        count,
    });
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a reaction from a message and broadcasts the updated count.
pub async fn remove_reaction(
    State(state): State<AppState>,
    Path((channel_id, message_id, emoji)): Path<(Uuid, Uuid, String)>,
    CurrentUser(user_id): CurrentUser,
) -> Result<StatusCode, ApiError> {
    let emoji = validate_emoji(&emoji)?;
    require_view_channel(&state, channel_id, user_id).await?;
    let message = state
        .repo
        .get_message(message_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if message.channel_id != Some(channel_id) {
        return Err(ApiError::NotFound);
    }
    state
        .repo
        .remove_reaction(message_id, user_id, &emoji)
        .await
        .map_err(api_error_from_repo)?;
    let count = reaction_count(&state, message_id, &emoji, user_id).await?;
    let _ = state.events.send(GatewayEvent::Reaction {
        message_id,
        emoji,
        count,
    });
    Ok(StatusCode::NO_CONTENT)
}
