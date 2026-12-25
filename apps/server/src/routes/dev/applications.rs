//! Application management for the developer platform.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{
    validate_application_name, Application, ApplicationWithSecret, CreateApplicationRequest,
    UpdateApplicationRequest,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Generates an opaque secret with 256 bits of entropy.
fn secret() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn client_id() -> String {
    Uuid::new_v4().simple().to_string()
}

/// Creates an application, its bot user and its first bot token.
pub async fn create_application(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateApplicationRequest>,
) -> Result<(StatusCode, Json<ApplicationWithSecret>), ApiError> {
    let name = validate_application_name(&req.name)?;
    let description = req.description.unwrap_or_default();
    let mut redirect_uris = Vec::new();
    for uri in req.redirect_uris {
        redirect_uris.push(sicard_core::validate_redirect_uri(&uri)?);
    }

    let slug: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let bot_username = format!("{}-bot", if slug.is_empty() { "sicard" } else { &slug });
    let bot_user = state
        .repo
        .create_bot_user(bot_username, name.clone())
        .await
        .map_err(api_error_from_repo)?;

    let client_secret = secret();
    let bot_token = secret();
    let application = Application {
        id: Uuid::new_v4(),
        owner_id: user_id,
        name,
        description,
        icon_url: None,
        client_id: client_id(),
        bot_user_id: Some(bot_user.id),
        redirect_uris,
        created_at: chrono::Utc::now(),
    };

    let stored = state
        .repo
        .create_application(application, client_secret.clone(), Some(bot_token.clone()))
        .await
        .map_err(api_error_from_repo)?;

    Ok((
        StatusCode::CREATED,
        Json(ApplicationWithSecret {
            application: stored,
            client_secret,
            bot_token: Some(bot_token),
        }),
    ))
}

/// Lists the caller's applications.
pub async fn list_applications(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Application>>, ApiError> {
    let apps = state
        .repo
        .list_applications(user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(apps))
}

async fn owned_application(state: &AppState, user_id: Uuid, id: Uuid) -> Result<Application, ApiError> {
    let app = state
        .repo
        .get_application(id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if app.owner_id != user_id {
        return Err(ApiError::Forbidden("you do not own this application".to_owned()));
    }
    Ok(app)
}

/// Fetches one application owned by the caller.
pub async fn get_application(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Application>, ApiError> {
    Ok(Json(owned_application(&state, user_id, id).await?))
}

/// Updates an application owned by the caller.
pub async fn update_application(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateApplicationRequest>,
) -> Result<Json<Application>, ApiError> {
    owned_application(&state, user_id, id).await?;
    let name = match req.name {
        Some(value) => Some(validate_application_name(&value)?),
        None => None,
    };
    let redirect_uris = match req.redirect_uris {
        Some(list) => {
            let mut out = Vec::new();
            for uri in list {
                out.push(sicard_core::validate_redirect_uri(&uri)?);
            }
            Some(out)
        }
        None => None,
    };
    let updated = state
        .repo
        .update_application(id, name, req.description, req.icon_url, redirect_uris)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(updated))
}

/// Deletes an application owned by the caller.
pub async fn delete_application(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    owned_application(&state, user_id, id).await?;
    state
        .repo
        .delete_application(id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Rotates the bot token, returning the new token once.
pub async fn rotate_bot_token(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<ApplicationWithSecret>, ApiError> {
    let application = owned_application(&state, user_id, id).await?;
    let bot_token = secret();
    state
        .repo
        .set_bot_token(id, bot_token.clone())
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(ApplicationWithSecret {
        application,
        client_secret: String::new(),
        bot_token: Some(bot_token),
    }))
}
