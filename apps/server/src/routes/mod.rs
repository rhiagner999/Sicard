//! HTTP router and middleware wiring.

pub mod attachments;
pub mod auth_routes;
pub mod channels;
pub mod gateway;
pub mod guilds;
pub mod messages;
pub mod roles;
pub mod voice;

use axum::{
    extract::State,
    response::IntoResponse,
    routing::{get, post, put},
    Json, Router,
};
use serde_json::json;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};

use crate::state::AppState;

/// Builds the complete API router with permissive CORS and HTTP tracing.
pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(health))
        .route("/api/v1/auth/register", post(auth_routes::register))
        .route("/api/v1/auth/login", post(auth_routes::login))
        .route("/api/v1/users/@me", get(auth_routes::me))
        .route(
            "/api/v1/guilds",
            get(guilds::list_guilds).post(guilds::create_guild),
        )
        .route(
            "/api/v1/guilds/{guild_id}/roles",
            get(roles::list_roles).post(roles::create_role),
        )
        .route(
            "/api/v1/guilds/{guild_id}/members/{user_id}/roles/{role_id}",
            put(roles::assign_role),
        )
        .route(
            "/api/v1/guilds/{guild_id}/channels",
            get(channels::list_channels).post(channels::create_channel),
        )
        .route(
            "/api/v1/channels/{channel_id}/messages",
            get(messages::list_messages).post(messages::post_message),
        )
        .route(
            "/api/v1/channels/{channel_id}/attachments",
            post(attachments::upload_attachment),
        )
        .route(
            "/api/v1/attachments/{id}",
            get(attachments::get_attachment),
        )
        .route(
            "/api/v1/channels/{channel_id}/voice/token",
            post(voice::voice_token),
        )
        .route("/api/v1/gateway", get(gateway::gateway))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

/// Health check reporting the active storage backend.
async fn health(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "status": "ok", "backend": state.repo.backend_name() }))
}
