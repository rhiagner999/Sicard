//! LiveKit access-token minting for voice channels.

use axum::{extract::{Path, State}, Json};
use chrono::Utc;
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    error::{api_error_from_repo, ApiError},
    state::AppState,
};

/// Response returned with a LiveKit room join token.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct VoiceTokenResponse {
    /// LiveKit server WebSocket URL.
    pub url: String,
    /// Signed LiveKit join token.
    pub token: String,
    /// Room name (the channel identifier).
    pub room: String,
}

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

/// Mints a 6-hour LiveKit join token for `channel_id`, or returns 501 if unconfigured.
pub async fn voice_token(
    State(state): State<AppState>,
    CurrentUser(user_id): CurrentUser,
    Path(channel_id): Path<Uuid>,
) -> Result<Json<VoiceTokenResponse>, ApiError> {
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

    if state
        .repo
        .get_channel(channel_id)
        .await
        .map_err(api_error_from_repo)?
        .is_none()
    {
        return Err(ApiError::NotFound);
    }

    let now = Utc::now().timestamp() as usize;
    let claims = LiveKitClaims {
        exp: now + 6 * 3600,
        iss: api_key,
        sub: user_id.to_string(),
        nbf: now - 10,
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

    Ok(Json(VoiceTokenResponse {
        url,
        token,
        room: channel_id.to_string(),
    }))
}
