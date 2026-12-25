//! Storage abstraction shared by the in-memory and Postgres backends.

pub mod memory;
pub mod pg;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{Channel, ChannelKind, Guild, Message, User};
use thiserror::Error;
use uuid::Uuid;

/// Domain-level storage failures that handlers translate into HTTP status codes.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RepoError {
    /// The requested username is already registered.
    #[error("username is already taken")]
    UsernameTaken,
    /// The referenced guild does not exist.
    #[error("guild not found")]
    GuildNotFound,
    /// The referenced channel does not exist.
    #[error("channel not found")]
    ChannelNotFound,
    /// The referenced user does not exist.
    #[error("user not found")]
    UserNotFound,
}

/// Persistence interface for Sicard entities.
#[async_trait]
pub trait Repo: Send + Sync {
    /// Inserts a new user and returns the created record.
    async fn create_user(
        &self,
        username: String,
        display_name: String,
        password_hash: String,
    ) -> anyhow::Result<User>;

    /// Looks up a user and its password hash by unique username.
    async fn find_user_by_username(&self, username: &str) -> anyhow::Result<Option<(User, String)>>;

    /// Looks up a user by identifier.
    async fn find_user(&self, id: Uuid) -> anyhow::Result<Option<User>>;

    /// Creates a guild owned by `owner_id`.
    async fn create_guild(&self, name: String, owner_id: Uuid) -> anyhow::Result<Guild>;

    /// Lists guilds the given user owns or belongs to.
    async fn list_guilds(&self, user_id: Uuid) -> anyhow::Result<Vec<Guild>>;

    /// Creates a channel in the given guild.
    async fn create_channel(
        &self,
        guild_id: Uuid,
        name: String,
        kind: ChannelKind,
    ) -> anyhow::Result<Channel>;

    /// Lists channels belonging to a guild.
    async fn list_channels(&self, guild_id: Uuid) -> anyhow::Result<Vec<Channel>>;

    /// Looks up a channel by identifier.
    async fn get_channel(&self, id: Uuid) -> anyhow::Result<Option<Channel>>;

    /// Inserts a message authored by `author_id` in `channel_id`.
    async fn insert_message(
        &self,
        channel_id: Uuid,
        author_id: Uuid,
        content: String,
    ) -> anyhow::Result<Message>;

    /// Lists messages in a channel, newest first, optionally before `before`.
    async fn list_messages(
        &self,
        channel_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<Message>>;

    /// Human-readable name of this backend, reported by `/health`.
    fn backend_name(&self) -> &'static str;
}
