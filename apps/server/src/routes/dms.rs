//! Direct-message channel endpoints.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sicard_core::{
    validate_message_content, validate_username, CreateDmRequest, DmChannel, Message,
    PostMessageRequest,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    routes::notify::notify_dm,
    state::{AppState, GatewayEvent},
};

/// Query parameters for paginating DM messages.
#[derive(Debug, Deserialize)]
pub struct ListDmMessagesQuery {
    /// Maximum number of messages to return (default 50, max 200).
    pub limit: Option<i64>,
    /// Return only messages created strictly before this RFC3339 timestamp.
    pub before: Option<String>,
}

/// Ensures `user_id` is a member of `dm_id`, returning all member IDs.
pub(crate) async fn require_dm_member(
    state: &AppState,
    dm_id: Uuid,
    user_id: Uuid,
) -> Result<Vec<Uuid>, ApiError> {
    let members = state
        .repo
        .dm_member_ids(dm_id)
        .await
        .map_err(api_error_from_repo)?;
    if !members.contains(&user_id) {
        return Err(ApiError::Forbidden("you are not a member of this DM".to_owned()));
    }
    Ok(members)
}

/// Lists DM channels the authenticated user belongs to.
pub async fn list_dms(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<DmChannel>>, ApiError> {
    let dms = state
        .repo
        .list_dms(user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(dms))
}

/// Opens an existing 2-person DM or creates a new one.
pub async fn open_dm(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateDmRequest>,
) -> Result<(StatusCode, Json<DmChannel>), ApiError> {
    let username = validate_username(&req.username)?;
    let dm = state
        .repo
        .open_dm(user_id, &username)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(dm)))
}

/// Lists messages in a DM channel, newest first (members only).
pub async fn list_dm_messages(
    State(state): State<AppState>,
    Path(dm_id): Path<Uuid>,
    Query(query): Query<ListDmMessagesQuery>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Message>>, ApiError> {
    require_dm_member(&state, dm_id, user_id).await?;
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
        .list_dm_messages(dm_id, limit, before, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(messages))
}

/// Posts a message to a DM channel and broadcasts a `dm` gateway event.
pub async fn post_dm_message(
    State(state): State<AppState>,
    Path(dm_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<PostMessageRequest>,
) -> Result<(StatusCode, Json<Message>), ApiError> {
    let content = validate_message_content(&req.content)?;
    let members = require_dm_member(&state, dm_id, user_id).await?;
    let message = state
        .repo
        .insert_dm_message(dm_id, user_id, content)
        .await
        .map_err(api_error_from_repo)?;
    let _ = state.events.send(GatewayEvent::Dm(message.clone()));
    notify_dm(&state, dm_id, message.id, user_id, &members).await;
    Ok((StatusCode::CREATED, Json(message)))
}
