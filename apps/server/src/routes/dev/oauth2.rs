//! OAuth2 authorization-code flow for third-party applications.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use chrono::{Duration, Utc};
use sicard_core::{
    normalize_scopes, OAuth2AuthorizeRequest, OAuth2TokenRequest, OAuth2TokenResponse,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Query parameters for the consent screen.
#[derive(Debug, Deserialize)]
pub struct AuthorizeQuery {
    /// Client id of the application.
    pub client_id: String,
    /// Requested redirect URI.
    pub redirect_uri: String,
    /// Space separated scopes.
    pub scope: Option<String>,
    /// Opaque state value.
    pub state: Option<String>,
}

/// What the consent screen needs to render.
#[derive(Debug, serde::Serialize)]
pub struct ConsentInfo {
    /// The application asking for access.
    pub application: sicard_core::Application,
    /// Normalized scopes.
    pub scopes: Vec<String>,
    /// Redirect URI the grant is bound to.
    pub redirect_uri: String,
    /// Echoed state.
    pub state: Option<String>,
}

/// Returns the consent information for an authorization request.
pub async fn authorize_info(
    State(state): State<AppState>,
    _user: CurrentUser,
    Query(query): Query<AuthorizeQuery>,
) -> Result<Json<ConsentInfo>, ApiError> {
    let application = state
        .repo
        .get_application_by_client_id(&query.client_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if !application.redirect_uris.is_empty()
        && !application.redirect_uris.iter().any(|uri| uri == &query.redirect_uri)
    {
        return Err(ApiError::BadRequest("redirect_uri is not registered".to_owned()));
    }
    let scopes = normalize_scopes(&[query.scope.unwrap_or_else(|| "identify".to_owned())])?;
    Ok(Json(ConsentInfo {
        application,
        scopes,
        redirect_uri: query.redirect_uri,
        state: query.state,
    }))
}

/// Approves an authorization request and returns a short-lived code.
pub async fn authorize(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<OAuth2AuthorizeRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let application = state
        .repo
        .get_application_by_client_id(&req.client_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if !application.redirect_uris.is_empty()
        && !application.redirect_uris.iter().any(|uri| uri == &req.redirect_uri)
    {
        return Err(ApiError::BadRequest("redirect_uri is not registered".to_owned()));
    }
    let scopes = normalize_scopes(&req.scopes)?;
    let code = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    state
        .repo
        .create_oauth_code(
            code.clone(),
            application.id,
            user_id,
            scopes,
            req.redirect_uri,
            Utc::now() + Duration::minutes(10),
        )
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(serde_json::json!({ "code": code, "state": req.state })))
}

/// Exchanges an authorization code for an access token.
pub async fn token(
    State(state): State<AppState>,
    Json(req): Json<OAuth2TokenRequest>,
) -> Result<Json<OAuth2TokenResponse>, ApiError> {
    let application = state
        .repo
        .get_application_by_client_id(&req.client_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let stored_secret = state
        .repo
        .application_secret_hash(application.id)
        .await
        .map_err(api_error_from_repo)?
        .unwrap_or_default();
    if stored_secret != req.client_secret {
        return Err(ApiError::Unauthorized);
    }
    let (application_id, user_id, scopes, redirect_uri) = state
        .repo
        .consume_oauth_code(&req.code)
        .await
        .map_err(api_error_from_repo)?
        .ok_or_else(|| ApiError::BadRequest("invalid or expired code".to_owned()))?;
    if application_id != application.id || redirect_uri != req.redirect_uri {
        return Err(ApiError::BadRequest("code does not match this client".to_owned()));
    }
    let access_token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    state
        .repo
        .create_oauth_token(
            access_token.clone(),
            application_id,
            user_id,
            scopes.clone(),
            Utc::now() + Duration::hours(1),
        )
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(OAuth2TokenResponse {
        access_token,
        token_type: "Bearer".to_owned(),
        expires_in: 3600,
        refresh_token: None,
        scope: scopes.join(" "),
    }))
}

/// Returns the grant behind an OAuth2 bearer token.
pub async fn me(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let token = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or(ApiError::Unauthorized)?
        .trim()
        .to_owned();
    let (application_id, user_id, scopes) = state
        .repo
        .find_oauth_token(&token)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::Unauthorized)?;
    let application = state
        .repo
        .get_application(application_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let user = state
        .repo
        .find_user(user_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(serde_json::json!({
        "application": application,
        "user": user,
        "scopes": scopes,
        "status": StatusCode::OK.as_u16(),
    })))
}
