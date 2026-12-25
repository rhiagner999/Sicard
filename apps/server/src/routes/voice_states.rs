//! Voice presence and LiveKit join/leave endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::Serialize;
use sicard_core::{ChannelKind, Permissions, UpdateVoiceStateRequest, VoiceJoinResponse, VoiceState};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::{AppState, GatewayEvent},
};

#[derive(Serialize)]
struct VideoGrant {
    #[serde(rename = "roomJoin")]
    room_join: bool,
    room: String,
}

#[derive(Serialize)]
struct LiveKitClaims {
    exp: usize,
    iss: String,
    sub: String,
    nbf: usize,
    video: VideoGrant,
}

fn require_livekit(state: &AppState) -> Result<(String, String, String), ApiError> {
    match (
        state.config.livekit_url.as_deref(),
        state.config.livekit_api_key.as_deref(),
        state.config.livekit_api_secret.as_deref(),
    ) {
        (Some(url), Some(key), Some(secret)) => {
            Ok((url.to_owned(), key.to_owned(), secret.to_owned()))
        }
        _ => Err(ApiError::NotImplemented(
            "LiveKit is not configured; set LIVEKIT_URL, LIVEKIT_API_KEY and LIVEKIT_API_SECRET"
                .to_owned(),
        )),
    }
}

fn mint_token(
    api_key: &str,
    api_secret: &str,
    user_id: Uuid,
    room: &str,
) -> Result<String, ApiError> {
    let now = Utc::now().timestamp() as usize;
    let claims = LiveKitClaims {
        exp: now + 6 * 3600,
        iss: api_key.to_owned(),
        sub: user_id.to_string(),
        nbf: now.saturating_sub(10),
        video: VideoGrant {
            room_join: true,
            room: room.to_owned(),
        },
    };
    let mut header = Header::new(Algorithm::HS256);
    header.typ = Some("JWT".to_owned());
    encode(
        &header,
        &claims,
        &EncodingKey::from_secret(api_secret.as_bytes()),
    )
    .map_err(|err| ApiError::Internal(anyhow::anyhow!("failed to sign LiveKit token: {err}")))
}

/// Joins a voice channel: records presence, mints a LiveKit token, and broadcasts the state.
pub async fn join(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<VoiceJoinResponse>, ApiError> {
    let (url, api_key, api_secret) = require_livekit(&state)?;

    let channel = state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .ok_or(ApiError::NotFound)?;
    if channel.kind != ChannelKind::Voice {
        return Err(ApiError::BadRequest("channel is not a voice channel".to_owned()));
    }

    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::CONNECT) {
        return Err(ApiError::Forbidden("missing CONNECT permission".to_owned()));
    }

    let session_id = Uuid::new_v4().to_string();
    let voice_state = state
        .repo
        .set_voice_state(channel_id, user_id, session_id, false, false)
        .await
        .map_err(api_error_from_repo)?;

    let room = channel_id.to_string();
    let token = mint_token(&api_key, &api_secret, user_id, &room)?;

    let _ = state.events.send(GatewayEvent::VoiceJoin(voice_state));

    Ok(Json(VoiceJoinResponse { url, token, room }))
}

/// Leaves a voice channel: clears presence and broadcasts the removal.
pub async fn leave(
    State(state): State<AppState>,
    Path(_channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<StatusCode, ApiError> {
    let cleared = state
        .repo
        .clear_voice_state(user_id)
        .await
        .map_err(api_error_from_repo)?;
    if let Some(prev) = cleared {
        let _ = state.events.send(GatewayEvent::VoiceLeave(prev));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Updates the caller's voice state (mute/deafen) within a channel they have joined.
pub async fn update_state(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
    Json(req): Json<UpdateVoiceStateRequest>,
) -> Result<Json<VoiceState>, ApiError> {
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::CONNECT) {
        return Err(ApiError::Forbidden("missing CONNECT permission".to_owned()));
    }

    let states = state
        .repo
        .list_voice_states(channel_id)
        .await
        .map_err(api_error_from_repo)?;
    if !states.iter().any(|s| s.user_id == user_id) {
        return Err(ApiError::NotFound);
    }

    // Empty session_id tells the repo to preserve the existing session.
    let voice_state = state
        .repo
        .set_voice_state(channel_id, user_id, String::new(), req.muted, req.deafened)
        .await
        .map_err(api_error_from_repo)?;

    let _ = state.events.send(GatewayEvent::VoiceState(voice_state.clone()));
    Ok(Json(voice_state))
}

/// Lists voice states for a channel (requires VIEW_CHANNEL).
pub async fn list_states(
    State(state): State<AppState>,
    Path(channel_id): Path<Uuid>,
    CurrentUser(user_id): CurrentUser,
) -> Result<Json<Vec<VoiceState>>, ApiError> {
    let perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    if !perms.contains(Permissions::VIEW_CHANNEL) {
        return Err(ApiError::Forbidden("missing required permission".to_owned()));
    }
    let states = state
        .repo
        .list_voice_states(channel_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(states))
}
