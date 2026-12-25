//! Custom emoji and sticker management.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{
    validate_emoji_name, CreateEmojiRequest, CreateStickerRequest, GuildEmoji, GuildSticker,
    Permissions,
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

async fn require_manage(state: &AppState, guild_id: Uuid, user_id: Uuid) -> Result<(), ApiError> {
    let permissions = state
        .repo
        .member_permissions(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !permissions.contains(Permissions::MANAGE_GUILD) && !permissions.contains(Permissions::ADMINISTRATOR)
    {
        return Err(ApiError::Forbidden("manage guild permission required".to_owned()));
    }
    Ok(())
}

/// Lists a guild's custom emoji.
pub async fn list_emojis(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(guild_id): Path<Uuid>,
) -> Result<Json<Vec<GuildEmoji>>, ApiError> {
    let _ = state
        .repo
        .member_permissions(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(
        state
            .repo
            .list_emojis(guild_id)
            .await
            .map_err(api_error_from_repo)?,
    ))
}

/// Adds a custom emoji to a guild.
pub async fn create_emoji(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(guild_id): Path<Uuid>,
    Json(req): Json<CreateEmojiRequest>,
) -> Result<(StatusCode, Json<GuildEmoji>), ApiError> {
    require_manage(&state, guild_id, user_id).await?;
    let name = validate_emoji_name(&req.name)?;
    if !(req.image_url.starts_with("https://") || req.image_url.starts_with("/api/v1/attachments/")) {
        return Err(ApiError::BadRequest(
            "image_url must be https:// or an uploaded attachment".to_owned(),
        ));
    }
    let emoji = GuildEmoji {
        id: Uuid::new_v4(),
        guild_id,
        name,
        image_url: req.image_url,
        uploader_id: Some(user_id),
        created_at: chrono::Utc::now(),
    };
    let stored = state
        .repo
        .create_emoji(emoji)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(stored)))
}

/// Deletes a guild emoji.
pub async fn delete_emoji(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path((guild_id, emoji_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    require_manage(&state, guild_id, user_id).await?;
    state
        .repo
        .delete_emoji(guild_id, emoji_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Lists a guild's stickers.
pub async fn list_stickers(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(guild_id): Path<Uuid>,
) -> Result<Json<Vec<GuildSticker>>, ApiError> {
    let _ = state
        .repo
        .member_permissions(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(
        state
            .repo
            .list_stickers(guild_id)
            .await
            .map_err(api_error_from_repo)?,
    ))
}

/// Adds a sticker to a guild.
pub async fn create_sticker(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(guild_id): Path<Uuid>,
    Json(req): Json<CreateStickerRequest>,
) -> Result<(StatusCode, Json<GuildSticker>), ApiError> {
    require_manage(&state, guild_id, user_id).await?;
    let name = sicard_core::validate_webhook_name(&req.name)?;
    let sticker = GuildSticker {
        id: Uuid::new_v4(),
        guild_id,
        name,
        description: req.description,
        image_url: req.image_url,
        uploader_id: Some(user_id),
        created_at: chrono::Utc::now(),
    };
    let stored = state
        .repo
        .create_sticker(sticker)
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(stored)))
}

/// Deletes a guild sticker.
pub async fn delete_sticker(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path((guild_id, sticker_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    require_manage(&state, guild_id, user_id).await?;
    state
        .repo
        .delete_sticker(guild_id, sticker_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
