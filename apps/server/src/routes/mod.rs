//! HTTP router and middleware wiring.

pub mod attachments;
pub mod auth_routes;
pub mod channel_permissions;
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
pub mod dev;
pub mod emojis;
pub mod voice_states;

use axum::{
    extract::State,
    response::IntoResponse,
    routing::{delete, get, patch, post, put},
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
            "/api/v1/guilds/{guild_id}/roles/{role_id}",
            patch(roles::update_role).delete(roles::delete_role),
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
            "/api/v1/channels/{channel_id}/permissions",
            get(channel_permissions::get_permissions),
        )
        .route(
            "/api/v1/channels/{channel_id}/overwrites",
            get(channel_permissions::list_overwrites).put(channel_permissions::upsert_overwrite),
        )
        .route(
            "/api/v1/channels/{channel_id}/overwrites/{overwrite_id}",
            delete(channel_permissions::delete_overwrite),
        )
        .route(
            "/api/v1/attachments/{id}",
            get(attachments::get_attachment),
        )
        .route(
            "/api/v1/channels/{channel_id}/voice/token",
            post(voice::voice_token),
        )
        .route(
            "/api/v1/channels/{channel_id}/voice/join",
            post(voice_states::join),
        )
        .route(
            "/api/v1/channels/{channel_id}/voice/leave",
            post(voice_states::leave),
        )
        .route(
            "/api/v1/channels/{channel_id}/voice/state",
            patch(voice_states::update_state),
        )
        .route(
            "/api/v1/channels/{channel_id}/voice/states",
            get(voice_states::list_states),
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
        .route(
            "/api/v1/applications",
            get(dev::applications::list_applications).post(dev::applications::create_application),
        )
        .route(
            "/api/v1/applications/{id}",
            get(dev::applications::get_application)
                .patch(dev::applications::update_application)
                .delete(dev::applications::delete_application),
        )
        .route(
            "/api/v1/applications/{id}/bot-token",
            post(dev::applications::rotate_bot_token),
        )
        .route("/api/v1/applications/{id}/webhooks", get(dev::webhooks::list_webhooks))
        .route("/api/v1/webhooks", post(dev::webhooks::create_webhook))
        .route("/api/v1/webhooks/{id}", axum::routing::delete(dev::webhooks::delete_webhook))
        .route("/api/v1/webhooks/{id}/{token}", post(dev::webhooks::execute_webhook))
        .route("/api/v1/oauth2/authorize", get(dev::oauth2::authorize_info).post(dev::oauth2::authorize))
        .route("/api/v1/oauth2/token", post(dev::oauth2::token))
        .route("/api/v1/oauth2/@me", get(dev::oauth2::me))
        .route("/api/v1/bot/@me", get(dev::bot::me))
        .route("/api/v1/bot/guilds", get(dev::bot::guilds))
        .route("/api/v1/bot/guilds/{guild_id}/join", post(dev::bot::join_guild))
        .route(
            "/api/v1/bot/channels/{channel_id}/messages",
            get(dev::bot::list_messages).post(dev::bot::post_message),
        )
        .route(
            "/api/v1/guilds/{guild_id}/emojis",
            get(emojis::list_emojis).post(emojis::create_emoji),
        )
        .route(
            "/api/v1/guilds/{guild_id}/emojis/{emoji_id}",
            axum::routing::delete(emojis::delete_emoji),
        )
        .route(
            "/api/v1/guilds/{guild_id}/stickers",
            get(emojis::list_stickers).post(emojis::create_sticker),
        )
        .route(
            "/api/v1/guilds/{guild_id}/stickers/{sticker_id}",
            axum::routing::delete(emojis::delete_sticker),
        )
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

/// Health check reporting the active storage backend.
async fn health(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "status": "ok", "backend": state.repo.backend_name() }))
}
