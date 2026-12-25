//! Registration, login, and current-user endpoints.

use axum::{extract::State, http::StatusCode, Json};
use sicard_core::{
    validate_display_name, validate_password, validate_username, AuthResponse, LoginRequest,
    RegisterRequest, User,
};

use crate::{
    auth::{encode_token, hash_password, verify_password, CurrentUser},
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Registers a new account and returns a signed bearer token.
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), ApiError> {
    let username = validate_username(&req.username)?;
    let display_name = validate_display_name(&req.display_name)?;
    let password = validate_password(&req.password)?;
    let password_hash = hash_password(&password)?;

    let user = state
        .repo
        .create_user(username, display_name, password_hash)
        .await
        .map_err(api_error_from_repo)?;
    let token = encode_token(user.id, &state.config.jwt_secret)?;
    Ok((StatusCode::CREATED, Json(AuthResponse { token, user })))
}

/// Authenticates a username/password pair and returns a signed bearer token.
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, ApiError> {
    let Some((user, password_hash)) = state
        .repo
        .find_user_by_username(req.username.trim())
        .await
        .map_err(api_error_from_repo)?
    else {
        return Err(ApiError::Unauthorized);
    };
    if !verify_password(&req.password, &password_hash) {
        return Err(ApiError::Unauthorized);
    }
    let token = encode_token(user.id, &state.config.jwt_secret)?;
    Ok(Json(AuthResponse { token, user }))
}

/// Returns the currently authenticated user.
pub async fn me(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<User>, ApiError> {
    let user = state
        .repo
        .find_user(user_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::Unauthorized)?;
    Ok(Json(user))
}
