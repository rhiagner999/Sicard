//! HTTP router and middleware wiring.

pub mod attachments;
pub mod auth_routes;
pub mod channels;
pub mod dms;
pub mod friends;
pub mod gateway;
pub mod guilds;
pub mod messages;
pub mod notifications;
pub mod notify;
pub mod reactions;
pub mod read_states;
pub mod roles;
pub mod search;
pub mod threads;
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
            "/api/v1/channels/{channel_id}/messages/{message_id}/reactions/{emoji}",
            put(reactions::add_reaction).delete(reactions::remove_reaction),
        )
        .route(
            "/api/v1/channels/{channel_id}/messages/{message_id}/threads",
            post(threads::create_thread),
        )
        .route(
            "/api/v1/channels/{channel_id}/threads",
            get(threads::list_threads),
        )
        .route(
            "/api/v1/channels/{channel_id}/ack",
            post(read_states::ack),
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
        .route("/api/v1/threads/{thread_id}/messages", get(threads::list_thread_messages).post(threads::post_thread_message))
        .route("/api/v1/friends", get(friends::list_friends))
        .route("/api/v1/friends/requests", post(friends::send_friend_request))
        .route("/api/v1/friends/requests/{username}/accept", post(friends::accept_friend_request))
        .route("/api/v1/friends/requests/{username}/decline", post(friends::decline_friend_request))
        .route("/api/v1/friends/{username}", axum::routing::delete(friends::remove_friend))
        .route("/api/v1/dms", get(dms::list_dms).post(dms::open_dm))
        .route("/api/v1/dms/{dm_id}/messages", get(dms::list_dm_messages).post(dms::post_dm_message))
        .route("/api/v1/notifications", get(notifications::list_notifications))
        .route("/api/v1/notifications/read", post(notifications::mark_notifications_read))
        .route("/api/v1/read-states", get(read_states::list_read_states))
        .route("/api/v1/search", get(search::search))
        .route("/api/v1/gateway", get(gateway::gateway))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

/// Health check reporting the active storage backend.
async fn health(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "status": "ok", "backend": state.repo.backend_name() }))
}
