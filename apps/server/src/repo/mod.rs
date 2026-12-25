//! Storage abstraction shared by the in-memory and Postgres backends.

pub mod memory;
pub mod pg;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{
    Application, Attachment, Channel, ChannelKind, ChannelOverwrite, DmChannel, Friend, Guild,
    GuildEmoji, GuildSticker, Message, Notification, Permissions, ReadState, Role, SearchHit, Thread,
    User, VoiceState, Webhook,
};
use std::collections::HashMap;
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
    /// The referenced message does not exist.
    #[error("message not found")]
    MessageNotFound,
    /// The referenced DM channel does not exist.
    #[error("dm not found")]
    DmNotFound,
    /// The referenced thread does not exist.
    #[error("thread not found")]
    ThreadNotFound,
    /// The user is not a member of the guild.
    #[error("not a guild member")]
    NotAMember,
    /// The referenced application does not exist.
    #[error("application not found")]
    ApplicationNotFound,
    /// The custom emoji name is already used in this guild.
    #[error("emoji name already taken")]
    EmojiNameTaken,
    /// The referenced emoji does not exist.
    #[error("emoji not found")]
    EmojiNotFound,
    /// The sticker name is already used in this guild.
    #[error("sticker name already taken")]
    StickerNameTaken,
    /// The referenced sticker does not exist.
    #[error("sticker not found")]
    StickerNotFound,
    /// The referenced webhook does not exist.
    #[error("webhook not found")]
    WebhookNotFound,
    /// The member/role association already exists.
    #[error("role already assigned")]
    RoleAlreadyAssigned,
    /// A friend request or friendship already exists.
    #[error("friend request already exists")]
    FriendRequestExists,
    /// The requested friendship does not exist.
    #[error("friend request not found")]
    FriendRequestNotFound,
    /// The user is not allowed to perform this DM action.
    #[error("not a dm member")]
    NotADmMember,
    /// A user cannot send a friend request to themselves.
    #[error("cannot friend yourself")]
    CannotFriendSelf,
    /// A user cannot open a DM with themselves.
    #[error("cannot DM yourself")]
    CannotDmSelf,
    /// The caller cannot act on a role at or above their own highest role.
    #[error("role hierarchy violation")]
    HierarchyViolation,
    /// The referenced overwrite does not exist.
    #[error("overwrite not found")]
    OverwriteNotFound,
    /// The user is not currently in a voice channel.
    #[error("voice state not found")]
    VoiceStateNotFound,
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

    /// Adds or updates a reaction on a message.
    async fn add_reaction(&self, message_id: Uuid, user_id: Uuid, emoji: &str) -> anyhow::Result<()>;

    /// Removes a reaction from a message.
    async fn remove_reaction(
        &self,
        message_id: Uuid,
        user_id: Uuid,
        emoji: &str,
    ) -> anyhow::Result<()>;

    /// Lists aggregated reactions for the given message IDs as seen by `viewer_id`.
    async fn list_reactions(
        &self,
        message_ids: &[Uuid],
        viewer_id: Uuid,
    ) -> anyhow::Result<HashMap<Uuid, Vec<sicard_core::Reaction>>>;

    /// Looks up a message by identifier.
    async fn get_message(&self, message_id: Uuid) -> anyhow::Result<Option<Message>>;

    /// Sends a friend request from `from` to the user named `to_username`.
    async fn send_friend_request(&self, from: Uuid, to_username: &str) -> anyhow::Result<Friend>;

    /// Responds to a pending friend request addressed to `to_user` from `from_username`.
    async fn respond_friend_request(
        &self,
        to_user: Uuid,
        from_username: &str,
        accept: bool,
    ) -> anyhow::Result<Option<Friend>>;

    /// Lists friends/requests for a user.
    async fn list_friends(&self, user_id: Uuid) -> anyhow::Result<Vec<Friend>>;

    /// Removes a friendship or pending request between two users.
    async fn remove_friend(&self, user_id: Uuid, other_username: &str) -> anyhow::Result<()>;

    /// Opens an existing 2-person DM or creates one.
    async fn open_dm(&self, user_a: Uuid, other_username: &str) -> anyhow::Result<DmChannel>;

    /// Lists DMs for a user.
    async fn list_dms(&self, user_id: Uuid) -> anyhow::Result<Vec<DmChannel>>;

    /// Returns member IDs of a DM channel.
    async fn dm_member_ids(&self, dm_id: Uuid) -> anyhow::Result<Vec<Uuid>>;

    /// Inserts a DM message.
    async fn insert_dm_message(
        &self,
        dm_id: Uuid,
        author_id: Uuid,
        content: String,
    ) -> anyhow::Result<Message>;

    /// Lists DM messages, newest first.
    async fn list_dm_messages(
        &self,
        dm_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
        viewer_id: Uuid,
    ) -> anyhow::Result<Vec<Message>>;

    /// Creates a thread on a parent message.
    async fn create_thread(
        &self,
        parent_message_id: Uuid,
        channel_id: Uuid,
        name: String,
    ) -> anyhow::Result<Thread>;

    /// Lists threads in a channel.
    async fn list_threads(&self, channel_id: Uuid) -> anyhow::Result<Vec<Thread>>;

    /// Gets a thread by id.
    async fn get_thread(&self, thread_id: Uuid) -> anyhow::Result<Option<Thread>>;

    /// Inserts a message into a thread.
    async fn insert_thread_message(
        &self,
        thread_id: Uuid,
        author_id: Uuid,
        content: String,
    ) -> anyhow::Result<Message>;

    /// Lists messages in a thread, newest first.
    async fn list_thread_messages(
        &self,
        thread_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
        viewer_id: Uuid,
    ) -> anyhow::Result<Vec<Message>>;

    /// Creates a notification for a user.
    async fn create_notification(
        &self,
        user_id: Uuid,
        kind: &str,
        payload: serde_json::Value,
    ) -> anyhow::Result<Notification>;

    /// Lists notifications for a user, newest first.
    async fn list_notifications(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> anyhow::Result<Vec<Notification>>;

    /// Marks notifications as read. When `ids` is None, marks all.
    async fn mark_notifications_read(
        &self,
        user_id: Uuid,
        ids: Option<Vec<Uuid>>,
    ) -> anyhow::Result<()>;

    /// Sets the last read message for a user in a channel.
    async fn set_last_read(
        &self,
        user_id: Uuid,
        channel_id: Uuid,
        message_id: Uuid,
    ) -> anyhow::Result<()>;

    /// Lists read states for a user.
    async fn list_read_states(&self, user_id: Uuid) -> anyhow::Result<Vec<ReadState>>;

    /// Searches messages visible to the user.
    async fn search_messages(
        &self,
        user_id: Uuid,
        q: &str,
        limit: i64,
        channel_id: Option<Uuid>,
    ) -> anyhow::Result<Vec<SearchHit>>;

    /// Looks up a user by username.
    async fn find_user_by_username_public(&self, username: &str) -> anyhow::Result<Option<User>>;

    /// Lists guild member user IDs (for mention notifications).
    async fn list_guild_member_ids(&self, guild_id: Uuid) -> anyhow::Result<Vec<Uuid>>;

    /// Returns the guild ID for a channel.
    async fn channel_guild_id(&self, channel_id: Uuid) -> anyhow::Result<Option<Uuid>>;

    /// Lists permission overwrites for a channel.
    async fn list_overwrites(&self, channel_id: Uuid) -> anyhow::Result<Vec<ChannelOverwrite>>;

    /// Creates or replaces a permission overwrite for a role or user on a channel.
    async fn upsert_overwrite(
        &self,
        channel_id: Uuid,
        role_id: Option<Uuid>,
        user_id: Option<Uuid>,
        allow: Permissions,
        deny: Permissions,
    ) -> anyhow::Result<ChannelOverwrite>;

    /// Deletes a permission overwrite by id.
    async fn delete_overwrite(&self, channel_id: Uuid, overwrite_id: Uuid) -> anyhow::Result<()>;

    /// Returns the role IDs assigned to a guild member, ordered with the default role first.
    async fn member_role_ids(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Vec<Uuid>>;

    /// Resolves the effective permissions for `user_id` in `channel_id`, applying overwrites.
    /// Returns `RepoError::NotAMember` when the user is not in the channel's guild.
    async fn channel_permissions(&self, channel_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions>;

    /// Records or updates a user's voice presence in a channel.
    async fn set_voice_state(
        &self,
        channel_id: Uuid,
        user_id: Uuid,
        session_id: String,
        muted: bool,
        deafened: bool,
    ) -> anyhow::Result<VoiceState>;

    /// Clears a user's voice presence (leave). Returns the cleared state if any.
    async fn clear_voice_state(&self, user_id: Uuid) -> anyhow::Result<Option<VoiceState>>;

    /// Lists voice states for a channel.
    async fn list_voice_states(&self, channel_id: Uuid) -> anyhow::Result<Vec<VoiceState>>;

    /// Updates a role with hierarchy enforcement relative to `actor_id`.
    async fn update_role(
        &self,
        guild_id: Uuid,
        actor_id: Uuid,
        role_id: Uuid,
        name: Option<String>,
        color: Option<u32>,
        permissions: Option<Permissions>,
        position: Option<i32>,
    ) -> anyhow::Result<Role>;

    /// Deletes a role with hierarchy enforcement relative to `actor_id`.
    async fn delete_role(&self, guild_id: Uuid, actor_id: Uuid, role_id: Uuid) -> anyhow::Result<()>;

    // --- Developer platform -------------------------------------------------

    /// Creates an application plus its bot token (when a bot was requested).
    async fn create_application(
        &self,
        application: Application,
        client_secret_hash: String,
        bot_token: Option<String>,
    ) -> anyhow::Result<Application>;

    /// Lists the applications owned by a user.
    async fn list_applications(&self, owner_id: Uuid) -> anyhow::Result<Vec<Application>>;

    /// Fetches an application by id.
    async fn get_application(&self, id: Uuid) -> anyhow::Result<Option<Application>>;

    /// Fetches an application by its public client id.
    async fn get_application_by_client_id(&self, client_id: &str) -> anyhow::Result<Option<Application>>;

    /// Updates mutable application fields.
    async fn update_application(
        &self,
        id: Uuid,
        name: Option<String>,
        description: Option<String>,
        icon_url: Option<String>,
        redirect_uris: Option<Vec<String>>,
    ) -> anyhow::Result<Application>;

    /// Deletes an application and its webhooks/tokens.
    async fn delete_application(&self, id: Uuid) -> anyhow::Result<()>;

    /// Returns the stored OAuth2 client secret hash.
    async fn application_secret_hash(&self, id: Uuid) -> anyhow::Result<Option<String>>;

    /// Rotates the bot token for an application.
    async fn set_bot_token(&self, application_id: Uuid, token: String) -> anyhow::Result<()>;

    /// Resolves an application from a bot token.
    async fn find_application_by_bot_token(&self, token: &str) -> anyhow::Result<Option<Application>>;

    /// Creates a webhook.
    async fn create_webhook(&self, webhook: Webhook) -> anyhow::Result<Webhook>;

    /// Lists an application's webhooks.
    async fn list_webhooks(&self, application_id: Uuid) -> anyhow::Result<Vec<Webhook>>;

    /// Deletes a webhook owned by an application.
    async fn delete_webhook(&self, id: Uuid, application_id: Uuid) -> anyhow::Result<()>;

    /// Resolves a webhook from its path token.
    async fn find_webhook_by_token(&self, token: &str) -> anyhow::Result<Option<Webhook>>;

    /// Stores a short-lived OAuth2 authorization code.
    async fn create_oauth_code(
        &self,
        code: String,
        application_id: Uuid,
        user_id: Uuid,
        scopes: Vec<String>,
        redirect_uri: String,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()>;

    /// Consumes an authorization code, returning its grant.
    async fn consume_oauth_code(&self, code: &str) -> anyhow::Result<Option<(Uuid, Uuid, Vec<String>, String)>>;

    /// Stores an issued OAuth2 access token.
    async fn create_oauth_token(
        &self,
        token: String,
        application_id: Uuid,
        user_id: Uuid,
        scopes: Vec<String>,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()>;

    /// Resolves an OAuth2 access token to its grant.
    async fn find_oauth_token(&self, token: &str) -> anyhow::Result<Option<(Uuid, Uuid, Vec<String>)>>;

    /// Lists guild ids a bot user is a member of.
    async fn list_bot_guilds(&self, bot_user_id: Uuid) -> anyhow::Result<Vec<Uuid>>;

    /// Adds a bot user to a guild.
    async fn add_bot_to_guild(&self, guild_id: Uuid, bot_user_id: Uuid) -> anyhow::Result<()>;

    /// Creates a bot user row (no password login).
    async fn create_bot_user(&self, username: String, display_name: String) -> anyhow::Result<User>;

    /// Creates a custom emoji for a guild.
    async fn create_emoji(&self, emoji: GuildEmoji) -> anyhow::Result<GuildEmoji>;

    /// Lists a guild's custom emoji.
    async fn list_emojis(&self, guild_id: Uuid) -> anyhow::Result<Vec<GuildEmoji>>;

    /// Deletes a guild emoji.
    async fn delete_emoji(&self, guild_id: Uuid, emoji_id: Uuid) -> anyhow::Result<()>;

    /// Creates a sticker for a guild.
    async fn create_sticker(&self, sticker: GuildSticker) -> anyhow::Result<GuildSticker>;

    /// Lists a guild's stickers.
    async fn list_stickers(&self, guild_id: Uuid) -> anyhow::Result<Vec<GuildSticker>>;

    /// Deletes a guild sticker.
    async fn delete_sticker(&self, guild_id: Uuid, sticker_id: Uuid) -> anyhow::Result<()>;

    /// Human-readable name of this backend, reported by `/health`.
    fn backend_name(&self) -> &'static str;
}
