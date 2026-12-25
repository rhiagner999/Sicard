//! Storage abstraction shared by the in-memory and Postgres backends.

pub mod memory;
pub mod pg;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{Attachment, Channel, ChannelKind, Guild, Message, Permissions, Role, User};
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
    /// The referenced role does not exist.
    #[error("role not found")]
    RoleNotFound,
    /// The referenced attachment does not exist.
    #[error("attachment not found")]
    AttachmentNotFound,
    /// The user is not a member of the guild.
    #[error("not a guild member")]
    NotAMember,
    /// The member/role association already exists.
    #[error("role already assigned")]
    RoleAlreadyAssigned,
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

    /// Creates a guild owned by `owner_id`, seeds @everyone/Owner roles, owner membership, and #general.
    async fn create_guild(&self, name: String, owner_id: Uuid) -> anyhow::Result<Guild>;

    /// Lists guilds the given user belongs to.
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

    /// Inserts a message authored by `author_id` in `channel_id` and associates attachments.
    async fn insert_message(
        &self,
        channel_id: Uuid,
        author_id: Uuid,
        content: String,
        attachment_ids: &[Uuid],
    ) -> anyhow::Result<Message>;

    /// Lists messages in a channel, newest first, optionally before `before`.
    async fn list_messages(
        &self,
        channel_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<Message>>;

    /// Adds a user to a guild and assigns the default @everyone role.
    async fn add_member(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<()>;

    /// Returns true if the user is a member of the guild.
    async fn is_member(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<bool>;

    /// Returns the union of permissions for all roles assigned to the member.
    async fn member_permissions(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions>;

    /// Lists roles in a guild.
    async fn list_roles(&self, guild_id: Uuid) -> anyhow::Result<Vec<Role>>;

    /// Creates a role in a guild.
    async fn create_role(
        &self,
        guild_id: Uuid,
        name: String,
        color: u32,
        permissions: Permissions,
    ) -> anyhow::Result<Role>;

    /// Assigns a role to a guild member.
    async fn assign_role(&self, guild_id: Uuid, user_id: Uuid, role_id: Uuid) -> anyhow::Result<()>;

    /// Stores attachment metadata.
    async fn create_attachment(
        &self,
        id: Uuid,
        channel_id: Uuid,
        uploader_id: Uuid,
        filename: String,
        content_type: String,
        byte_size: i64,
        storage_path: String,
    ) -> anyhow::Result<Attachment>;

    /// Looks up attachment metadata by id.
    async fn get_attachment(&self, id: Uuid) -> anyhow::Result<Option<Attachment>>;

    /// Lists attachments belonging to a channel.
    async fn list_attachments_for_channel(&self, channel_id: Uuid) -> anyhow::Result<Vec<Attachment>>;

    /// Human-readable name of this backend, reported by `/health`.
    fn backend_name(&self) -> &'static str;
}
