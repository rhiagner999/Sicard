//! Message listing and posting endpoints.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sicard_core::{validate_message_content, Message, PostMessageRequest};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Query parameters for listing channel messages.
#[derive(Debug, Deserialize)]
pub struct ListMessagesQuery {
    /// Maximum number of messages to return (default 50, max 200).
    pub limit: Option<i64>,
    /// Return only messages created strictly before this RFC3339 timestamp.
    pub before: Option<String>,
}

/// Lists messages in a channel, newest first.
pub async fn list_messages(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    Query(query): Query<ListMessagesQuery>,
    _current: CurrentUser,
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

    if state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .is_none()
    {
        return Err(ApiError::NotFound);
    }

    let messages = state
        .repo
        .list_messages(channel_id, limit, before)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(messages))
}

/// Posts a message to a channel and broadcasts it to gateway clients.
pub async fn post_message(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<PostMessageRequest>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    let content = validate_message_content(&req.content)?;

    if state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .is_none()
    {
        return Err(ApiError::NotFound);
    }

    let message = state
        .repo
        .insert_message(channel_id, user_id, content)
        .await
        .map_err(api_error_from_repo)?;
    let _ = state.events.send(message.clone());
    Ok((StatusCode::CREATED, Json(message)))
}
