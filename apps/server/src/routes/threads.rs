//! Thread creation, listing, and messaging endpoints.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sicard_core::{
    validate_message_content, validate_thread_name, CreateThreadRequest, Message, Permissions,
    PostThreadMessageRequest, Thread,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    routes::notify::notify_mentions,
    state::{AppState, GatewayEvent},
};

/// Query parameters for paginating thread messages.
#[derive(Debug, Deserialize)]
pub struct ListThreadMessagesQuery {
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
    if !perms.contains(perm) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    Ok(())
}

/// Creates a thread on a message in a channel (requires SEND_MESSAGES).
pub async fn create_thread(
    State(state): State<AppState>,
    Path((channel_id, message_id)): Path<(Uuid, Uuid)>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateThreadRequest>,
) -> Result<(StatusCode, Json<Thread>), ApiError> {
    let name = validate_thread_name(&req.name)?;
    require_channel_perm(&state, channel_id, user_id, Permissions::SEND_MESSAGES).await?;
    let thread = state
        .repo
        .create_thread(message_id, channel_id, name)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(thread)))
}

/// Lists threads in a channel (requires VIEW_CHANNEL).
pub async fn list_threads(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Thread>>, ApiError> {
    require_channel_perm(&state, channel_id, user_id, Permissions::VIEW_CHANNEL).await?;
    let threads = state
        .repo
        .list_threads(channel_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(threads))
}

/// Lists messages in a thread, newest first (requires VIEW_CHANNEL).
pub async fn list_thread_messages(
    State(state): State<AppState>,
    Path(thread_id): Path<Uuid>,
    Query(query): Query<ListThreadMessagesQuery>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Message>>, ApiError> {
    let thread = state
        .repo
        .get_thread(thread_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    require_channel_perm(&state, thread.channel_id, user_id, Permissions::VIEW_CHANNEL).await?;
    let before = match query.before {
        Some(raw) => Some(
            DateTime::parse_from_rfc3339(&raw)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|_| ApiError::BadRequest("'before' must be an RFC3339 timestamp".into()))?,
        ),
        None => None,
    };
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let messages = state
        .repo
        .list_thread_messages(thread_id, limit, before, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(messages))
}

/// Posts a message to a thread and broadcasts it to gateway clients.
pub async fn post_thread_message(
    State(state): State<AppState>,
    Path(thread_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<PostThreadMessageRequest>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    let content = validate_message_content(&req.content)?;
    let thread = state
        .repo
        .get_thread(thread_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    require_channel_perm(&state, thread.channel_id, user_id, Permissions::SEND_MESSAGES).await?;
    let message = state
        .repo
        .insert_thread_message(thread_id, user_id, content.clone())
        .await
        .map_err(api_error_from_repo)?;
    let _ = state.events.send(GatewayEvent::Message(message.clone()));
    if let Some(guild_id) = state
        .repo
        .channel_guild_id(thread.channel_id)
        .await
        .map_err(api_error_from_repo)?
    {
        notify_mentions(&state, guild_id, thread.channel_id, &content, message.id, user_id).await;
    }
    Ok((StatusCode::CREATED, Json(message)))
}
