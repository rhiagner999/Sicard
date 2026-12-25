//! Friend request and friendship management endpoints.

use axum::{extract::State, http::StatusCode, Json};
use sicard_core::{validate_username, Friend, FriendRequestBody};

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    routes::notify::notify_friend_request,
    state::AppState,
};

/// Lists the authenticated user's friends and pending requests.
pub async fn list_friends(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Friend>>, ApiError> {
    let friends = state
        .repo
        .list_friends(user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(friends))
}

/// Sends a friend request to the user with the given username.
pub async fn send_friend_request(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<FriendRequestBody>,
) -> Result<(StatusCode, Json<Friend>), ApiError> {
    let username = validate_username(&req.username)?;
    let friend = state
        .repo
        .send_friend_request(user_id, &username)
        .await
        .map_err(api_error_from_repo)?;
    notify_friend_request(&state, friend.user.id, user_id).await;
    Ok((StatusCode::CREATED, Json(friend)))
}

/// Accepts a pending friend request from `username`.
pub async fn accept_friend_request(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    axum::extract::Path(username): axum::extract::Path<String>,
) -> Result<Json<Friend>, ApiError> {
    let username = validate_username(&username)?;
    let friend = state
        .repo
        .respond_friend_request(user_id, &username, true)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(friend))
}

/// Declines a pending friend request from `username`.
pub async fn decline_friend_request(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    axum::extract::Path(username): axum::extract::Path<String>,
) -> Result<StatusCode, ApiError> {
    let username = validate_username(&username)?;
    let _ = state
        .repo
        .respond_friend_request(user_id, &username, false)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes a friendship or pending request with `username`.
pub async fn remove_friend(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    axum::extract::Path(username): axum::extract::Path<String>,
) -> Result<StatusCode, ApiError> {
    let username = validate_username(&username)?;
    state
        .repo
        .remove_friend(user_id, &username)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
