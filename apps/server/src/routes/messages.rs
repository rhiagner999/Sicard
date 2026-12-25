//! Message listing and posting endpoints.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sicard_core::{validate_message_content, Message, Permissions, PostMessageRequest};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::{AppState, GatewayEvent},
};

/// Query parameters for listing channel messages.
#[derive(Debug, Deserialize)]
pub struct ListMessagesQuery {
    /// Maximum number of messages to return (default 50, max 200).
    pub limit: Option<i64>,
    /// Return only messages created strictly before this RFC3339 timestamp.
    pub before: Option<String>,
}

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
        .member_permissions(channel.guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(perm) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    Ok(())
}

/// Lists messages in a channel, newest first (requires VIEW_CHANNEL).
pub async fn list_messages(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    Query(query): Query<ListMessagesQuery>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Message>>, ApiError> {
    let before = match query.before {
        Some(raw) => Some(
            DateTime::parse_from_rfc3339(&raw)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| ApiError::BadRequest("'before' must be an RFC3339 timestamp".into()))?,
        ),
        None => None,
    };
    let limit = query.limit.unwrap_or(50).clamp(1, 200);

    require_channel_perm(&state, channel_id, user_id, Permissions::VIEW_CHANNEL).await?;

    let mut messages = state
        .repo
        .list_messages(channel_id, limit, before)
        .await
        .map_err(api_error_from_repo)?;
    let ids: Vec<Uuid> = messages.iter().map(|m| m.id).collect();
    let reactions = state
        .repo
        .list_reactions(&ids, user_id)
        .await
        .map_err(api_error_from_repo)?;
    for m in &mut messages {
        if let Some(r) = reactions.get(&m.id) {
            m.reactions = r.clone();
        }
    }
    Ok(Json(messages))
}

/// Posts a message to a channel and broadcasts it to gateway clients (requires SEND_MESSAGES).
pub async fn post_message(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<PostMessageRequest>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    let content = validate_message_content(&req.content)?;

    require_channel_perm(&state, channel_id, user_id, Permissions::SEND_MESSAGES).await?;

    if !req.attachment_ids.is_empty() {
        require_channel_perm(&state, channel_id, user_id, Permissions::ATTACH_FILES).await?;
    }

    let message = state
        .repo
        .insert_message(channel_id, user_id, content.clone(), &req.attachment_ids)
        .await
        .map_err(api_error_from_repo)?;
    let _ = state.events.send(GatewayEvent::Message(message.clone()));

    // Mention notifications (best-effort, small helper logic)
    if let Some(guild_id) = state
        .repo
        .channel_guild_id(channel_id)
        .await
        .map_err(api_error_from_repo)?
    {
        crate::routes::notify::notify_mentions(
            &state,
            guild_id,
            channel_id,
            &content,
            message.id,
            user_id,
        )
        .await;
    }

    Ok((StatusCode::CREATED, Json(message)))
}
