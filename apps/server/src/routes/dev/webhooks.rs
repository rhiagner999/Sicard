//! Webhook management and execution.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{validate_message_content, validate_webhook_name, CreateWebhookRequest, Webhook, WebhookExecuteRequest};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Creates a webhook for one channel of an application the caller owns.
pub async fn create_webhook(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateWebhookRequest>,
) -> Result<(StatusCode, Json<Webhook>), ApiError> {
    let name = validate_webhook_name(&req.name)?;
    let application = state
        .repo
        .list_applications(user_id)
        .await
        .map_err(api_error_from_repo)?
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::BadRequest("create an application first".to_owned()))?;

    let channel = state
        .repo
        .get_channel(req.channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    let permissions = state
        .repo
        .channel_permissions(channel.id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !permissions.contains(sicard_core::Permissions::MANAGE_CHANNELS)
        && !permissions.contains(sicard_core::Permissions::ADMINISTRATOR)
    {
        return Err(ApiError::Forbidden("manage channels permission required".to_owned()));
    }

    let webhook = Webhook {
        id: Uuid::new_v4(),
        application_id: application.id,
        channel_id: req.channel_id,
        name,
        token: format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
        avatar_url: None,
        created_at: chrono::Utc::now(),
    };
    let stored = state
        .repo
        .create_webhook(webhook)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(stored)))
}

/// Lists an application's webhooks.
pub async fn list_webhooks(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(application_id): Path<Uuid>,
) -> Result<Json<Vec<Webhook>>, ApiError> {
    let app = state
        .repo
        .get_application(application_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if app.owner_id != user_id {
        return Err(ApiError::Forbidden("you do not own this application".to_owned()));
    }
    let hooks = state
        .repo
        .list_webhooks(application_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(hooks))
}

/// Deletes a webhook owned by the caller's application.
pub async fn delete_webhook(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let apps = state
        .repo
        .list_applications(user_id)
        .await
        .map_err(api_error_from_repo)?;
    for app in apps {
        if state
            .repo
            .list_webhooks(app.id)
            .await
            .map_err(api_error_from_repo)?
            .iter()
            .any(|hook| hook.id == id)
        {
            state
                .repo
                .delete_webhook(id, app.id)
                .await
                .map_err(api_error_from_repo)?;
            return Ok(StatusCode::NO_CONTENT);
        }
    }
    Err(ApiError::NotFound)
}

/// Executes a webhook: posts a message into its channel with no user token.
pub async fn execute_webhook(
    State(state): State<AppState>,
    Path((id, token)): Path<(Uuid, String)>,
    Json(req): Json<WebhookExecuteRequest>,
) -> Result<(StatusCode, Json<sicard_core::Message>), ApiError> {
    let webhook = state
        .repo
        .find_webhook_by_token(&token)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if webhook.id != id {
        return Err(ApiError::NotFound);
    }
    let content = validate_message_content(&req.content)?;
    let author = state
        .repo
        .get_application(webhook.application_id)
        .await
        .map_err(api_error_from_repo)?
        .and_then(|app| app.bot_user_id)
        .ok_or_else(|| ApiError::BadRequest("webhook application has no bot user".to_owned()))?;
    let message = state
        .repo
        .insert_message(webhook.channel_id, author, content, &[])
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(message)))
}
