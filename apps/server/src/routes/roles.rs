//! Role management endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use sicard_core::{CreateRoleRequest, Permissions, Role, UpdateRoleRequest};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Ensures the caller is a guild member and has the required permission.
async fn require_guild_perm(
    state: &AppState,
    guild_id: Uuid,
    user_id: Uuid,
    perm: Permissions,
) -> Result<(), ApiError> {
    let is_member = state
        .repo
        .is_member(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let perms = state
        .repo
        .member_permissions(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(perm) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    Ok(())
}

/// Lists roles in a guild (members only).
pub async fn list_roles(
    State(state): State<AppState>,
    Path(guild_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<Role>>, ApiError> {
    let is_member = state
        .repo
        .is_member(guild_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !is_member {
        return Err(ApiError::Forbidden("you are not a member of this guild".to_owned()));
    }
    let roles = state
        .repo
        .list_roles(guild_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(roles))
}

/// Creates a role in a guild (requires MANAGE_ROLES).
pub async fn create_role(
    State(state): State<AppState>,
    Path(guild_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<CreateRoleRequest>,
) -> Result<(StatusCode, Json<Role>), ApiError> {
    require_guild_perm(&state, guild_id, user_id, Permissions::MANAGE_ROLES).await?;
    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(ApiError::BadRequest("role name must be between 1 and 64 characters".to_owned()));
    }
    let role = state
        .repo
        .create_role(
            guild_id,
            name.to_owned(),
            req.color,
            Permissions::from_bits(req.permissions),
        )
        .await
        .map_err(api_error_from_repo)?;
    Ok((StatusCode::CREATED, Json(role)))
}

/// Assigns a role to a guild member (requires MANAGE_ROLES).
pub async fn assign_role(
    State(state): State<AppState>,
    Path((guild_id, user_id, role_id)): Path<(Uuid, Uuid, Uuid)>,
    CurrentUser(actor): CurrentUser,
) -> Result<StatusCode, ApiError> {
    require_guild_perm(&state, guild_id, actor, Permissions::MANAGE_ROLES).await?;
    state
        .repo
        .assign_role(guild_id, user_id, role_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Updates a role (requires MANAGE_ROLES; hierarchy enforced by storage).
pub async fn update_role(
    State(state): State<AppState>,
    Path((guild_id, role_id)): Path<(Uuid, Uuid)>,
    CurrentUser(actor): CurrentUser,
    Json(req): Json<UpdateRoleRequest>,
) -> Result<Json<Role>, ApiError> {
    require_guild_perm(&state, guild_id, actor, Permissions::MANAGE_ROLES).await?;

    if let Some(ref name) = req.name {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 64 {
            return Err(ApiError::BadRequest(
                "role name must be between 1 and 64 characters".to_owned(),
            ));
        }
    }

    let role = state
        .repo
        .update_role(
            guild_id,
            actor,
            role_id,
            req.name.as_ref().map(|n| n.trim().to_owned()),
            req.color,
            req.permissions.map(Permissions::from_bits),
            req.position,
        )
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(role))
}

/// Deletes a role (requires MANAGE_ROLES; hierarchy enforced by storage).
pub async fn delete_role(
    State(state): State<AppState>,
    Path((guild_id, role_id)): Path<(Uuid, Uuid)>,
    CurrentUser(actor): CurrentUser,
) -> Result<StatusCode, ApiError> {
    require_guild_perm(&state, guild_id, actor, Permissions::MANAGE_ROLES).await?;
    state
        .repo
        .delete_role(guild_id, actor, role_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(StatusCode::NO_CONTENT)
}
