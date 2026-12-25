//! HTTP error type and JSON error responses.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use sicard_core::{ApiMessage, ValidationError};

use crate::repo::RepoError;

/// Errors returned by API handlers.
#[derive(Debug)]
pub enum ApiError {
    /// Invalid request payload or query parameter.
    BadRequest(String),
    /// Missing or invalid bearer token.
    Unauthorized,
    /// Requested resource does not exist.
    NotFound,
    /// Resource conflicts with existing state (e.g. duplicate username).
    Conflict(String),
    /// Optional feature is not configured (LiveKit voice).
    NotImplemented(String),
    /// Unexpected internal failure; logged and hidden from the client.
    Internal(anyhow::Error),
}

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        Self::Internal(err)
    }
}

impl From<ValidationError> for ApiError {
    fn from(err: ValidationError) -> Self {
        Self::BadRequest(err.to_string())
    }
}

/// Translates a repository error into an HTTP error, preserving known domain conflicts.
pub fn api_error_from_repo(err: anyhow::Error) -> ApiError {
    match err.downcast_ref::<RepoError>() {
        Some(RepoError::UsernameTaken) => ApiError::Conflict(err.to_string()),
        Some(RepoError::GuildNotFound)
        | Some(RepoError::ChannelNotFound)
        | Some(RepoError::UserNotFound) => ApiError::NotFound,
        None => ApiError::Internal(err),
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, "bad_request", message),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "authentication required".to_owned(),
            ),
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found",
                "resource not found".to_owned(),
            ),
            Self::Conflict(message) => (StatusCode::CONFLICT, "conflict", message),
            Self::NotImplemented(message) => {
                (StatusCode::NOT_IMPLEMENTED, "voice_not_configured", message)
            }
            Self::Internal(err) => {
                tracing::error!(error = %err, error_debug = ?err, "internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "internal server error".to_owned(),
                )
            }
        };

        let body = ApiMessage {
            error: code.to_owned(),
            message,
        };
        (status, Json(body)).into_response()
    }
}
