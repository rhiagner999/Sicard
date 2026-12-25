//! LiveKit access-token minting and voice presence endpoints.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::Serialize;
use uuid::Uuid;

use sicard_core::{ChannelKind, Permissions, UpdateVoiceStateRequest, VoiceJoinResponse, VoiceState};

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

fn mint_livekit_token(
    state: &AppState,
    user_id: Uuid,
    channel_id: Uuid,
) -> Result<VoiceJoinResponse, ApiError> {
    let (url, api_key, api_secret) = match (
        state.config.livekit_url.as_deref(),
        state.config.livekit_api_key.as_deref(),
        state.config.livekit_api_secret.as_deref(),
    ) {
        (Some(url), Some(key), Some(secret)) => (url.to_owned(), key.to_owned(), secret.to_owned()),
        _ => {
            return Err(ApiError::NotImplemented(
                "LiveKit is not configured; set LIVEKIT_URL, LIVEKIT_API_KEY and LIVEKIT_API_SECRET"
                    .to_owned(),
            ));
        }
    };

    let now = Utc::now().timestamp() as usize;
    let claims = LiveKitClaims {
        exp: now + 6 * 3600,
        iss: api_key,
        sub: user_id.to_string(),
        nbf: now.saturating_sub(10),
        video: VideoGrant {
            room_join: true,
            room: channel_id.to_string(),
        },
    };
    let mut header = Header::new(Algorithm::HS256);
    header.typ = Some("JWT".to_owned());
    let token = encode(
        &header,
        &claims,
        &EncodingKey::from_secret(api_secret.as_bytes()),
    )
    .map_err(|err| ApiError::Internal(anyhow::anyhow!("failed to sign LiveKit token: {err}")))?;

    Ok(VoiceJoinResponse {
        url,
        token,
        room: channel_id.to_string(),
    })
}

/// Mints a 6-hour LiveKit join token for `channel_id`, or returns 501 if unconfigured.
pub async fn voice_token(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(channel_id): Path<Uuid>,
) -> Result<Json<VoiceJoinResponse>, ApiError> {
    if state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .is_none()
    {
        return Err(ApiError::NotFound);
    }
    let resp = mint_livekit_token(&state, user_id, channel_id)?;
    Ok(Json(resp))
}

/// Joins a voice channel: records presence and returns a LiveKit token.
pub async fn join_voice(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(channel_id): Path<Uuid>,
) -> Result<Json<VoiceJoinResponse>, ApiError> {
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

    let resp = mint_livekit_token(&state, user_id, channel_id)?;
    let session_id = Uuid::new_v4().to_string();
    let voice_state = state
        .repo
        .set_voice_state(channel_id, user_id, session_id, false, false)
        .await
        .map_err(api_error_from_repo)?;
    let _ = state.events.send(GatewayEvent::VoiceJoin(voice_state));
    Ok(Json(resp))
}

/// Leaves the current voice channel (clears presence).
pub async fn leave_voice(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(_channel_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let cleared = state
        .repo
        .clear_voice_state(user_id)
        .await
        .map_err(api_error_from_repo)?;
    if let Some(vs) = cleared {
        let _ = state.events.send(GatewayEvent::VoiceLeave(vs));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Updates the caller's voice state (mute/deafen).
pub async fn update_voice_state(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(_channel_id): Path<Uuid>,
    Json(req): Json<UpdateVoiceStateRequest>,
) -> Result<Json<VoiceState>, ApiError> {
    // Preserve existing channel/session by reading current state; repo upsert needs channel.
    // We require the user to already be in voice; use a simple approach: read via listing is not available,
    // so clear+error is not right. Instead, fetch by trying to set on existing state.
    // The repo doesn't expose get_voice_state; handle by checking via list on all? Not available.
    // Pragmatic: store current state in memory by looking up channel states is not efficient.
    // Easier: ask repo to update by user - but our trait doesn't have that. 
    // Workaround: require client to be in voice by using clear_voice_state result pattern is wrong.
    // We'll implement by listing: find the user's voice state from channel states is not possible without channel.
    // So: use a DB/memory lookup through a small helper method on repo? Not in trait.
    // Instead, we make this endpoint accept channel_id as the source of truth and require the user be in that channel.
    let channel_id = _channel_id;
    // Determine current session by setting with a stable session. We need existing session.
    // Since trait lacks get, we do: set_voice_state will preserve joined_at when same channel but we don't know session.
    // Simplest: generate a new session_id on mute toggle? That would break LiveKit identity - bad.
    // Better: add a get_voice_state? Not in spec. But we can implement by listing channel states.
    let states = state
        .repo
        .list_voice_states(channel_id)
        .await
        .map_err(api_error_from_repo)?;
    let Some(existing) = states.into_iter().find(|s| s.user_id == user_id) else {
        return Err(ApiError::NotFound);
    };
    // Empty session_id tells the repo to preserve the existing session.
    let vs = state
        .repo
        .set_voice_state(channel_id, user_id, String::new(), req.muted, req.deafened)
        .await
        .map_err(api_error_from_repo)?;
    let _ = state.events.send(GatewayEvent::VoiceState(vs.clone()));
    Ok(Json(vs))
}

/// Lists voice presence for a channel (members only).
pub async fn list_voice_states(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(channel_id): Path<Uuid>,
) -> Result<Json<Vec<VoiceState>>, ApiError> {
    // membership check via channel_permissions
    let _perms = state
        .repo
        .channel_permissions(channel_id, user_id)
        .await
        .map_err(api_error_from_repo)?;
    let states = state
        .repo
        .list_voice_states(channel_id)
        .await
        .map_err(api_error_from_repo)?;
    Ok(Json(states))
}
