//! Notification listing and read-marking endpoints.

use axum::{extract::{Query, State}, http::StatusCode, Json};
use serde::Deserialize;
use sicard_core::{MarkNotificationsReadRequest, Notification};

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Query parameters for listing notifications.
#[derive(Debug, Deserialize)]
pub struct ListNotificationsQuery {
    /// Maximum number of notifications to return (default 50, max 200).
    pub limit: Option<i64>,
}

/// Lists the authenticated user's notifications, newest first.
pub async fn list_notifications(
    State(state): State<AppState>,
    Query(query): Query<ListNotificationsQuery>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Notification>>, ApiError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let notifications = state
        .repo
        .list_notifications(user_id, limit)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(notifications))
}

/// Marks given notifications (or all when `ids` is omitted) as read.
pub async fn mark_notifications_read(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<MarkNotificationsReadRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .repo
        .mark_notifications_read(user_id, req.ids)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
