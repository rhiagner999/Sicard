//! Shared application state passed to every route.

use std::sync::Arc;

use sicard_core::Message;
use tokio::sync::broadcast;

use crate::{config::Config, repo::Repo};

/// State shared across all handlers and extractors.
#[derive(Clone)]
pub struct AppState {
    /// Active storage backend.
    pub repo: Arc<dyn Repo>,
    /// Loaded server configuration.
    pub config: Arc<Config>,
    /// Broadcast channel used to push new messages to gateway sockets.
    pub events: broadcast::Sender<Message>,
}
