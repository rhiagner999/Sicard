//! Password hashing, JWTs, and the `CurrentUser` request extractor.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{extract::FromRef, extract::FromRequestParts, http::header};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{error::ApiError, state::AppState};

/// Claims embedded in Sicard bearer tokens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject (user identifier).
    pub sub: Uuid,
    /// Expiration timestamp in seconds since epoch.
    pub exp: usize,
}

/// Hashes a plaintext password with Argon2id and a random salt.
pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|err| anyhow::anyhow!("password hashing failed: {err}"))?;
    Ok(hash.to_string())
}

/// Verifies a plaintext password against a PHC-formatted Argon2 hash.
pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// Signs a 7-day HS256 bearer token for `user_id`.
pub fn encode_token(user_id: Uuid, secret: &str) -> anyhow::Result<String> {
    let exp = (Utc::now() + Duration::days(7)).timestamp() as usize;
    let claims = Claims { sub: user_id, exp };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(Into::into)
}

/// Decodes and validates an HS256 bearer token.
pub fn decode_token(token: &str, secret: &str) -> anyhow::Result<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )?;
    Ok(data.claims)
}

/// Extractor yielding the authenticated user's identifier.
#[derive(Debug, Clone, Copy)]
pub struct CurrentUser(pub Uuid);

impl<S> FromRequestParts<S> for CurrentUser
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(ApiError::Unauthorized)?;
        let token = header
            .strip_prefix("Bearer ")
            .ok_or(ApiError::Unauthorized)?
            .trim();
        if token.is_empty() {
            return Err(ApiError::Unauthorized);
        }

        let state = AppState::from_ref(state);
        let claims = decode_token(token, &state.config.jwt_secret)
            .map_err(|_| ApiError::Unauthorized)?;
        let user = state
            .repo
            .find_user(claims.sub)
            .await
            .map_err(ApiError::Internal)?
            .ok_or(ApiError::Unauthorized)?;
        Ok(Self(user.id))
    }
}

/// Extractor for bot-authenticated requests (`Authorization: Bot <token>`).
#[derive(Debug, Clone)]
pub struct BotAuth {
    /// The application the token belongs to.
    pub application: sicard_core::Application,
    /// The bot user id.
    pub bot_user_id: Uuid,
}

impl<S> FromRequestParts<S> for BotAuth
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &S,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(ApiError::Unauthorized)?;
        let token = header
            .strip_prefix("Bot ")
            .ok_or(ApiError::Unauthorized)?
            .trim()
            .to_owned();
        if token.is_empty() {
            return Err(ApiError::Unauthorized);
        }
        let state = AppState::from_ref(state);
        let application = state
            .repo
            .find_application_by_bot_token(&token)
            .await
            .map_err(ApiError::Internal)?
            .ok_or(ApiError::Unauthorized)?;
        let bot_user_id = application.bot_user_id.ok_or(ApiError::Unauthorized)?;
        Ok(Self {
            application,
            bot_user_id,
        })
    }
}
