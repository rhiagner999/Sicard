//! Shared application state passed to every route.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{config::Config, repo::Repo};

/// Events broadcast to websocket gateway clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", content = "data", rename_all = "snake_case")]
pub enum GatewayEvent {
    /// A new channel message was posted.
    Message(sicard_core::Message),
    /// A reaction count changed on a message.
    Reaction {
        /// Message identifier.
        message_id: Uuid,
        /// Emoji that changed.
        emoji: String,
        /// New count.
        count: i64,
    },
    /// A new DM message was posted.
    Dm(sicard_core::Message),
    /// A notification was created for a user.
    Notification(sicard_core::Notification),
    /// A user joined a voice channel.
    VoiceJoin(sicard_core::VoiceState),
    /// A user left a voice channel.
    VoiceLeave(sicard_core::VoiceState),
    /// A user's voice state was updated (mute/deafen).
    VoiceState(sicard_core::VoiceState),
}

/// State shared across all handlers and extractors.
#[derive(Clone)]
pub struct AppState {
    /// Active storage backend.
    pub repo: Arc<dyn Repo>,
    /// Loaded server configuration.
    pub config: Arc<Config>,
    /// Broadcast channel used to push events to gateway sockets.
    pub events: broadcast::Sender<GatewayEvent>,
}
