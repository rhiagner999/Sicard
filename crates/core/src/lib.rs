//! Shared domain types and validation for Sicard.
//!
//! All wire types use snake_case JSON field names so the API and clients agree
//! on a single representation.

pub mod permissions;

pub use permissions::{Permissions, Role};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;
use std::collections::HashMap;

/// The kind of a guild channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChannelKind {
    /// Text chat channel.
    Text,
    /// Voice channel backed by LiveKit.
    Voice,
}

/// A registered user as exposed by the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct User {
    /// Stable user identifier.
    pub id: Uuid,
    /// Unique login name.
    pub username: String,
    /// Human-readable display name.
    pub display_name: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Whether this account is a bot user owned by an application.
    #[serde(default)]
    pub is_bot: bool,
}

/// A guild (server) owning channels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Guild {
    /// Stable guild identifier.
    pub id: Uuid,
    /// Guild name.
    pub name: String,
    /// Identifier of the user who owns the guild.
    pub owner_id: Uuid,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// A channel within a guild.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Channel {
    /// Stable channel identifier.
    pub id: Uuid,
    /// Identifier of the guild this channel belongs to.
    pub guild_id: Uuid,
    /// Channel name.
    pub name: String,
    /// Text or voice channel.
    pub kind: ChannelKind,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// A file attached to a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Attachment {
    /// Stable attachment identifier.
    pub id: Uuid,
    /// Channel the attachment belongs to.
    pub channel_id: Uuid,
    /// User who uploaded the attachment.
    pub uploader_id: Uuid,
    /// Original filename as provided by the client.
    pub filename: String,
    /// MIME content type.
    pub content_type: String,
    /// Size in bytes.
    pub byte_size: i64,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// A single chat message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Message {
    /// Stable message identifier.
    pub id: Uuid,
    /// Identifier of the guild channel containing this message, if any.
    pub channel_id: Option<Uuid>,
    /// Identifier of the DM channel containing this message, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dm_channel_id: Option<Uuid>,
    /// Identifier of the thread this message belongs to, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Uuid>,
    /// Identifier of the message author.
    pub author_id: Uuid,
    /// Author's username at the time the message was created.
    pub author_name: String,
    /// Message body.
    pub content: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Attachments associated with this message.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// Reactions on this message, with counts and caller state.
    #[serde(default)]
    pub reactions: Vec<Reaction>,
}

/// Aggregated reaction on a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Reaction {
    /// Emoji identifier (unicode or custom name).
    pub emoji: String,
    /// Number of users who reacted with this emoji.
    pub count: i64,
    /// Whether the requesting user reacted with this emoji.
    pub me: bool,
}

/// A direct-message channel between users.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DmChannel {
    /// Stable DM channel identifier.
    pub id: Uuid,
    /// Members of the DM.
    pub members: Vec<User>,
    /// Timestamp of the most recent message, if any.
    pub last_message_at: Option<DateTime<Utc>>,
}

/// Friendship status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FriendStatus {
    /// Request sent but not yet accepted.
    Pending,
    /// Friendship accepted.
    Accepted,
    /// One side has blocked the other.
    Blocked,
}

/// A friend relationship as seen by a user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Friend {
    /// The other user.
    pub user: User,
    /// Current relationship status.
    pub status: FriendStatus,
}

/// A thread attached to a parent message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Thread {
    /// Stable thread identifier.
    pub id: Uuid,
    /// Parent message identifier.
    pub parent_message_id: Uuid,
    /// Channel containing the thread.
    pub channel_id: Uuid,
    /// Thread name.
    pub name: String,
    /// Number of messages in the thread.
    pub message_count: i64,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// A user notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Notification {
    /// Stable notification identifier.
    pub id: Uuid,
    /// Notification kind (e.g. "mention", "dm", "friend_request").
    pub kind: String,
    /// Arbitrary JSON payload.
    pub payload: serde_json::Value,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Whether the notification has been read.
    pub read: bool,
}

/// A message search hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchHit {
    /// The matched message.
    pub message: Message,
    /// Name of the channel containing the message (or "DM" for DM hits).
    pub channel_name: String,
}

/// Query parameters for message search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchQuery {
    /// Search text.
    pub q: String,
    /// Maximum number of results.
    pub limit: Option<i64>,
    /// Optional channel scope.
    pub channel_id: Option<Uuid>,
}

/// A read-state entry for a channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ReadState {
    /// Channel identifier.
    pub channel_id: Uuid,
    /// Last read message identifier.
    pub last_read_message_id: Uuid,
}

/// A per-channel permission overwrite for a role or a specific member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChannelOverwrite {
    /// Stable overwrite identifier.
    pub id: Uuid,
    /// Channel this overwrite applies to.
    pub channel_id: Uuid,
    /// Target role, if this is a role overwrite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<Uuid>,
    /// Target user, if this is a member overwrite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<Uuid>,
    /// Permissions explicitly allowed.
    pub allow: Permissions,
    /// Permissions explicitly denied.
    pub deny: Permissions,
}

/// A user's presence in a voice channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct VoiceState {
    /// User identifier.
    pub user_id: Uuid,
    /// Username for display.
    pub username: String,
    /// Channel the user is connected to.
    pub channel_id: Uuid,
    /// Whether the user is self-muted.
    pub muted: bool,
    /// Whether the user is self-deafened.
    pub deafened: bool,
    /// When the user joined the channel.
    pub joined_at: DateTime<Utc>,
}

/// Response returned when joining a voice channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct VoiceJoinResponse {
    /// LiveKit server WebSocket URL.
    pub url: String,
    /// Signed LiveKit join token.
    pub token: String,
    /// Room name (the channel identifier).
    pub room: String,
}

/// Placeholder map type re-exported for convenience in consumers.
pub type ReactionMap = HashMap<Uuid, Vec<Reaction>>;

/// Request body for `POST /api/v1/auth/register`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisterRequest {
    /// Desired login name.
    pub username: String,
    /// Desired display name.
    pub display_name: String,
    /// Plaintext password, hashed server-side.
    pub password: String,
}

/// Request body for `POST /api/v1/auth/login`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LoginRequest {
    /// Login name.
    pub username: String,
    /// Plaintext password.
    pub password: String,
}

/// Request body for `POST /api/v1/guilds`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateGuildRequest {
    /// Guild name.
    pub name: String,
}

/// Request body for creating a channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateChannelRequest {
    /// Channel name.
    pub name: String,
    /// Text or voice.
    pub kind: ChannelKind,
}

/// Request body for `POST /api/v1/channels/{channel_id}/messages`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PostMessageRequest {
    /// Message body.
    pub content: String,
    /// Attachment IDs to associate with the message.
    #[serde(default)]
    pub attachment_ids: Vec<Uuid>,
}

/// Request body for creating/opening a DM.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateDmRequest {
    /// Username to open a DM with.
    pub username: String,
}

/// Request body for sending a friend request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FriendRequestBody {
    /// Username to befriend.
    pub username: String,
}

/// Request body for creating a thread.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateThreadRequest {
    /// Thread name.
    pub name: String,
}

/// Request body for posting a thread message.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PostThreadMessageRequest {
    /// Message body.
    pub content: String,
}

/// Request body for acknowledging a channel read position.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AckRequest {
    /// Last read message id.
    pub message_id: Uuid,
}

/// Request body for marking notifications as read.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MarkNotificationsReadRequest {
    /// Specific notification IDs to mark read; all when omitted.
    pub ids: Option<Vec<Uuid>>,
}

/// Request body for `POST /api/v1/guilds/{guild_id}/roles`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateRoleRequest {
    /// Role name.
    pub name: String,
    /// Packed RGB color.
    #[serde(default)]
    pub color: u32,
    /// Permission bitset.
    #[serde(default)]
    pub permissions: u64,
}

/// Request body for `PATCH /api/v1/guilds/{guild_id}/roles/{role_id}`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UpdateRoleRequest {
    /// New role name.
    #[serde(default)]
    pub name: Option<String>,
    /// New packed RGB color.
    #[serde(default)]
    pub color: Option<u32>,
    /// New permission bitset.
    #[serde(default)]
    pub permissions: Option<u64>,
    /// New sort position.
    #[serde(default)]
    pub position: Option<i32>,
}

/// Request body for `PUT /api/v1/channels/{channel_id}/overwrites`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UpsertOverwriteRequest {
    /// Target role id (exactly one of `role_id` or `user_id` must be set).
    #[serde(default)]
    pub role_id: Option<Uuid>,
    /// Target user id.
    #[serde(default)]
    pub user_id: Option<Uuid>,
    /// Permission bits to allow.
    #[serde(default)]
    pub allow: u64,
    /// Permission bits to deny.
    #[serde(default)]
    pub deny: u64,
}

/// Request body for `PATCH /api/v1/channels/{channel_id}/voice/state`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct UpdateVoiceStateRequest {
    /// Whether the user is self-muted.
    pub muted: bool,
    /// Whether the user is self-deafened.
    pub deafened: bool,
}

/// Response body for channel permission resolution.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ChannelPermissionsResponse {
    /// Effective permission bits for the caller.
    pub permissions: u64,
}

/// Successful authentication response containing a bearer token.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AuthResponse {
    /// Signed JWT to send in `Authorization: Bearer <token>`.
    pub token: String,
    /// Authenticated user.
    pub user: User,
}

/// Generic error response body.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ApiMessage {
    /// Machine-readable error code.
    pub error: String,
    /// Human-readable explanation.
    pub message: String,
}

/// Errors produced by input validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ValidationError {
    /// Username length outside 3..=32 characters.
    #[error("username must be between 3 and 32 characters")]
    UsernameLength,
    /// Username contains characters outside `[A-Za-z0-9_.-]`.
    #[error("username may only contain ASCII letters, digits, '_', '-', and '.'")]
    UsernameCharacters,
    /// Password length outside 8..=128 characters.
    #[error("password must be between 8 and 128 characters")]
    PasswordLength,
    /// Display name length outside 1..=48 characters.
    #[error("display name must be between 1 and 48 characters")]
    DisplayNameLength,
    /// Guild name length outside 2..=64 characters.
    #[error("guild name must be between 2 and 64 characters")]
    GuildNameLength,
    /// Channel name length outside 1..=64 characters.
    #[error("channel name must be between 1 and 64 characters")]
    ChannelNameLength,
    /// Application name length outside 2..=64 characters.
    #[error("application name must be between 2 and 64 characters")]
    ApplicationNameInvalid,
    /// Webhook name length outside 1..=80 characters.
    #[error("webhook name must be between 1 and 80 characters")]
    WebhookNameInvalid,
    /// Custom emoji name is not 2..=32 lowercase letters, digits or underscores.
    #[error("emoji name must be 2-32 characters of lowercase letters, digits or underscores")]
    EmojiNameInvalid,
    /// Requested OAuth2 scopes are unknown or duplicated.
    #[error("unknown or duplicated OAuth2 scope")]
    ScopesInvalid,
    /// Message content is blank.
    #[error("message content must not be empty")]
    EmptyMessage,
    /// Message content exceeds 4000 characters.
    #[error("message content must be at most 4000 characters")]
    MessageTooLong,
    /// Emoji is empty or too long.
    #[error("emoji must be between 1 and 32 characters")]
    EmojiInvalid,
    /// Thread name length outside 1..=80 characters.
    #[error("thread name must be between 1 and 80 characters")]
    ThreadNameLength,
    /// Search query is empty or too long.
    #[error("search query must be between 1 and 100 characters")]
    SearchQueryInvalid,
    /// Application name length outside 2..=64 characters.
    #[error("application name must be between 2 and 64 characters")]
    ApplicationNameLength,
    /// Webhook name length outside 1..=80 characters.
    #[error("webhook name must be between 1 and 80 characters")]
    WebhookNameLength,
    /// OAuth2 scope list is invalid (empty, too many, duplicate, or unknown).
    #[error("invalid OAuth2 scopes")]
    InvalidScopes,
    /// Redirect URI is invalid.
    #[error("redirect URI must be an https URL (or http://localhost for development)")]
    RedirectUriInvalid,
}

/// Validates and trims a username: 3..=32 chars of ASCII alphanumerics, `_`, `-`, `.`.
pub fn validate_username(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(3..=32).contains(&len) {
        return Err(ValidationError::UsernameLength);
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(ValidationError::UsernameCharacters);
    }
    Ok(trimmed.to_owned())
}

/// Validates a password: 8..=128 characters (not trimmed, whitespace is significant).
pub fn validate_password(input: &str) -> Result<String, ValidationError> {
    let len = input.chars().count();
    if !(8..=128).contains(&len) {
        return Err(ValidationError::PasswordLength);
    }
    Ok(input.to_owned())
}

/// Validates and trims a display name: 1..=48 characters.
pub fn validate_display_name(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(1..=48).contains(&len) {
        return Err(ValidationError::DisplayNameLength);
    }
    Ok(trimmed.to_owned())
}

/// Validates and trims a guild name: 2..=64 characters.
pub fn validate_guild_name(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(2..=64).contains(&len) {
        return Err(ValidationError::GuildNameLength);
    }
    Ok(trimmed.to_owned())
}

/// Validates and trims a channel name: 1..=64 characters.
pub fn validate_channel_name(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(1..=64).contains(&len) {
        return Err(ValidationError::ChannelNameLength);
    }
    Ok(trimmed.to_owned())
}

/// Validates message content: trimmed non-empty, at most 4000 characters.
pub fn validate_message_content(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::EmptyMessage);
    }
    if trimmed.chars().count() > 4000 {
        return Err(ValidationError::MessageTooLong);
    }
    Ok(trimmed.to_owned())
}

/// Validates an emoji token: 1..=32 chars after trim, non-empty.
pub fn validate_emoji(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(1..=32).contains(&len) {
        return Err(ValidationError::EmojiInvalid);
    }
    Ok(trimmed.to_owned())
}

/// Validates a thread name: 1..=80 chars after trim.
pub fn validate_thread_name(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(1..=80).contains(&len) {
        return Err(ValidationError::ThreadNameLength);
    }
    Ok(trimmed.to_owned())
}

/// Validates a search query: 1..=100 chars after trim.
pub fn validate_search_query(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(1..=100).contains(&len) {
        return Err(ValidationError::SearchQueryInvalid);
    }
    Ok(trimmed.to_owned())
}

/// Validates and trims an application name: 2..=64 characters.
pub fn validate_application_name(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(2..=64).contains(&len) {
        return Err(ValidationError::ApplicationNameLength);
    }
    Ok(trimmed.to_owned())
}

/// Validates and trims a webhook name: 1..=80 characters.
pub fn validate_webhook_name(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let len = trimmed.chars().count();
    if !(1..=80).contains(&len) {
        return Err(ValidationError::WebhookNameLength);
    }
    Ok(trimmed.to_owned())
}

/// OAuth2 scopes supported by the first developer-platform slice.
pub const OAUTH2_SCOPES: &[&str] = &[
    "identity.read",
    "guilds.read",
    "messages.read",
    "messages.write",
    "bot",
];

/// Validates and normalizes an OAuth2 scope list.
///
/// Scopes are space- or comma-delimited in requests but stored as a normalized
/// unique list. Unknown scopes are rejected.
pub fn normalize_scopes(input: &[String]) -> Result<Vec<String>, ValidationError> {
    let mut out: Vec<String> = Vec::new();
    for raw in input {
        for part in raw.split(|c: char| c == ' ' || c == ',' || c.is_whitespace()) {
            let s = part.trim();
            if s.is_empty() {
                continue;
            }
            if !OAUTH2_SCOPES.iter().any(|allowed| *allowed == s) {
                return Err(ValidationError::InvalidScopes);
            }
            if !out.iter().any(|x| x == s) {
                out.push(s.to_owned());
            }
        }
    }
    if out.is_empty() {
        return Err(ValidationError::InvalidScopes);
    }
    Ok(out)
}

/// Parses a scope string (space-delimited) into a normalized scope list.
pub fn parse_scope_string(input: &str) -> Result<Vec<String>, ValidationError> {
    let parts: Vec<String> = input
        .split_whitespace()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_owned())
        .collect();
    normalize_scopes(&parts)
}

/// Validates a redirect URI. Only https:// URIs are accepted, except http://localhost for local dev.
pub fn validate_redirect_uri(input: &str) -> Result<String, ValidationError> {
    let trimmed = input.trim();
    let is_https = trimmed.starts_with("https://");
    let is_local_http = trimmed.starts_with("http://localhost") || trimmed.starts_with("http://localhost:") || trimmed.starts_with("http://127.0.0.1") || trimmed.starts_with("http://[::1]");
    if !(is_https || is_local_http) || trimmed.chars().any(|c| c.is_control() || c == ' ') {
        return Err(ValidationError::RedirectUriInvalid);
    }
    Ok(trimmed.to_owned())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_valid_and_trimmed() {
        assert_eq!(validate_username("  alice_01.x-y  ").unwrap(), "alice_01.x-y");
        assert_eq!(validate_username("abc").unwrap(), "abc");
        assert_eq!(validate_username(&"a".repeat(32)).unwrap(), "a".repeat(32));
    }

    #[test]
    fn username_invalid() {
        assert_eq!(validate_username("ab"), Err(ValidationError::UsernameLength));
        assert_eq!(
            validate_username(&"a".repeat(33)),
            Err(ValidationError::UsernameLength)
        );
        assert_eq!(
            validate_username("bad name"),
            Err(ValidationError::UsernameCharacters)
        );
        assert_eq!(
            validate_username("bad@name"),
            Err(ValidationError::UsernameCharacters)
        );
        assert_eq!(
            validate_username("ünicode"),
            Err(ValidationError::UsernameCharacters)
        );
    }

    #[test]
    fn short_password_rejected() {
        assert_eq!(
            validate_password("short"),
            Err(ValidationError::PasswordLength)
        );
        assert_eq!(validate_password("12345678").unwrap(), "12345678");
        assert_eq!(
            validate_password(&"p".repeat(129)),
            Err(ValidationError::PasswordLength)
        );
    }

    #[test]
    fn message_empty_and_over_long() {
        assert_eq!(
            validate_message_content(""),
            Err(ValidationError::EmptyMessage)
        );
        assert_eq!(
            validate_message_content("   \n\t "),
            Err(ValidationError::EmptyMessage)
        );
        assert_eq!(
            validate_message_content(&"x".repeat(4001)),
            Err(ValidationError::MessageTooLong)
        );
        assert_eq!(
            validate_message_content(&"x".repeat(4000)).unwrap(),
            "x".repeat(4000)
        );
    }

    #[test]
    fn message_content_is_trimmed() {
        assert_eq!(validate_message_content("  hello world \n").unwrap(), "hello world");
    }

    #[test]
    fn guild_name_bounds() {
        assert_eq!(validate_guild_name("a"), Err(ValidationError::GuildNameLength));
        assert_eq!(
            validate_guild_name(&"g".repeat(65)),
            Err(ValidationError::GuildNameLength)
        );
        assert_eq!(validate_guild_name("  ab  ").unwrap(), "ab");
        assert_eq!(validate_guild_name(&"g".repeat(64)).unwrap(), "g".repeat(64));
    }

    #[test]
    fn display_and_channel_name_bounds() {
        assert_eq!(
            validate_display_name(""),
            Err(ValidationError::DisplayNameLength)
        );
        assert_eq!(
            validate_display_name(&"d".repeat(49)),
            Err(ValidationError::DisplayNameLength)
        );
        assert_eq!(
            validate_channel_name(""),
            Err(ValidationError::ChannelNameLength)
        );
        assert_eq!(
            validate_channel_name(&"c".repeat(65)),
            Err(ValidationError::ChannelNameLength)
        );
    }

    #[test]
    fn emoji_validation() {
        assert_eq!(validate_emoji("👍").unwrap(), "👍");
        assert_eq!(validate_emoji("  :fire:  ").unwrap(), ":fire:");
        assert_eq!(validate_emoji(""), Err(ValidationError::EmojiInvalid));
        assert_eq!(validate_emoji("   "), Err(ValidationError::EmojiInvalid));
        assert_eq!(validate_emoji(&"e".repeat(33)), Err(ValidationError::EmojiInvalid));
    }

    #[test]
    fn thread_name_validation() {
        assert_eq!(validate_thread_name("Bug report").unwrap(), "Bug report");
        assert_eq!(validate_thread_name(""), Err(ValidationError::ThreadNameLength));
        assert_eq!(
            validate_thread_name(&"t".repeat(81)),
            Err(ValidationError::ThreadNameLength)
        );
    }

    #[test]
    fn search_query_validation() {
        assert_eq!(validate_search_query("  hello world ").unwrap(), "hello world");
        assert_eq!(validate_search_query(""), Err(ValidationError::SearchQueryInvalid));
        assert_eq!(validate_search_query("   "), Err(ValidationError::SearchQueryInvalid));
        assert_eq!(
            validate_search_query(&"q".repeat(101)),
            Err(ValidationError::SearchQueryInvalid)
        );
    }
}

// ---------------------------------------------------------------------------
// Developer platform
// ---------------------------------------------------------------------------

/// A registered application owned by a user. Applications own bots, OAuth2
/// clients and webhooks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Application {
    /// Stable application identifier.
    pub id: Uuid,
    /// Owning user.
    pub owner_id: Uuid,
    /// Display name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Optional icon URL.
    pub icon_url: Option<String>,
    /// Public OAuth2 client id.
    pub client_id: String,
    /// Bot user backing this application, when one was created.
    pub bot_user_id: Option<Uuid>,
    /// Allowed OAuth2 redirect URIs.
    pub redirect_uris: Vec<String>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// An application plus its one-time secrets, returned only on creation or
/// token rotation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ApplicationWithSecret {
    /// The application.
    pub application: Application,
    /// OAuth2 client secret.
    pub client_secret: String,
    /// Bot token, when a bot user was created.
    pub bot_token: Option<String>,
}

/// Body for creating an application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateApplicationRequest {
    /// Display name.
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: Option<String>,
    /// Allowed redirect URIs.
    #[serde(default)]
    pub redirect_uris: Vec<String>,
}

/// Body for updating an application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub struct UpdateApplicationRequest {
    /// New name.
    pub name: Option<String>,
    /// New description.
    pub description: Option<String>,
    /// New icon URL.
    pub icon_url: Option<String>,
    /// New redirect URI list.
    pub redirect_uris: Option<Vec<String>>,
}

/// A webhook that posts into one channel without a user token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Webhook {
    /// Webhook id.
    pub id: Uuid,
    /// Owning application.
    pub application_id: Uuid,
    /// Target channel.
    pub channel_id: Uuid,
    /// Display name used on messages.
    pub name: String,
    /// Secret path token.
    pub token: String,
    /// Optional avatar URL.
    pub avatar_url: Option<String>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// Body for creating a webhook.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateWebhookRequest {
    /// Target channel.
    pub channel_id: Uuid,
    /// Display name.
    pub name: String,
}

/// Body posted to a webhook endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WebhookExecuteRequest {
    /// Message content.
    pub content: String,
    /// Override the webhook name for this message.
    #[serde(default)]
    pub username: Option<String>,
    /// Override the avatar for this message.
    #[serde(default)]
    pub avatar_url: Option<String>,
}

/// Body for the OAuth2 consent step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OAuth2AuthorizeRequest {
    /// Client id of the application.
    pub client_id: String,
    /// Redirect URI the code is bound to.
    pub redirect_uri: String,
    /// Requested scopes.
    pub scopes: Vec<String>,
    /// Opaque value echoed back to the client.
    #[serde(default)]
    pub state: Option<String>,
}

/// Body for exchanging an authorization code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OAuth2TokenRequest {
    /// Client id.
    pub client_id: String,
    /// Client secret.
    pub client_secret: String,
    /// Authorization code.
    pub code: String,
    /// Redirect URI used in the authorize step.
    pub redirect_uri: String,
}

/// Token response for the OAuth2 code exchange.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OAuth2TokenResponse {
    /// Access token.
    pub access_token: String,
    /// Always "Bearer".
    pub token_type: String,
    /// Lifetime in seconds.
    pub expires_in: i64,
    /// Refresh token, when issued.
    pub refresh_token: Option<String>,
    /// Space separated scopes.
    pub scope: String,
}

/// What a bot sees about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BotInfo {
    /// The application the bot belongs to.
    pub application: Application,
    /// The bot user.
    pub user: User,
    /// Guilds the bot is a member of.
    pub guilds: Vec<Uuid>,
}

#[cfg(test)]
mod dev_platform_tests {
    use super::*;

    #[test]
    fn application_and_webhook_names_are_validated() {
        assert!(validate_application_name("Sicard Bot").is_ok());
        assert!(validate_application_name("x").is_err());
        assert!(validate_webhook_name("  builds  ").is_ok());
        assert!(validate_webhook_name("   ").is_err());
    }

    #[test]
    fn scopes_are_normalized_and_unknown_ones_rejected() {
        let scopes = normalize_scopes(&["bot messages.read".to_owned()]).unwrap();
        assert_eq!(scopes, vec!["bot".to_owned(), "messages.read".to_owned()]);
        assert!(normalize_scopes(&["unknown.scope".to_owned()]).is_err());
    }
}

// ---------------------------------------------------------------------------
// Custom emoji and stickers
// ---------------------------------------------------------------------------

/// A custom emoji owned by a guild.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GuildEmoji {
    /// Emoji id.
    pub id: Uuid,
    /// Owning guild.
    pub guild_id: Uuid,
    /// Short name used as `:name:`.
    pub name: String,
    /// Image URL (uploaded attachment or external URL).
    pub image_url: String,
    /// Who added it.
    pub uploader_id: Option<Uuid>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// A sticker owned by a guild.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GuildSticker {
    /// Sticker id.
    pub id: Uuid,
    /// Owning guild.
    pub guild_id: Uuid,
    /// Display name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Image URL.
    pub image_url: String,
    /// Who added it.
    pub uploader_id: Option<Uuid>,
    /// Creation time.
    pub created_at: DateTime<Utc>,
}

/// Body for creating a custom emoji or sticker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateEmojiRequest {
    /// Short name (2..=32 characters, lowercase letters, digits and underscores).
    pub name: String,
    /// Image URL.
    pub image_url: String,
}

/// Body for creating a sticker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateStickerRequest {
    /// Display name.
    pub name: String,
    /// Short description.
    #[serde(default)]
    pub description: String,
    /// Image URL.
    pub image_url: String,
}

/// Validates a custom emoji name: 2..=32 lowercase letters, digits or underscores.
pub fn validate_emoji_name(input: &str) -> Result<String, ValidationError> {
    let value = input.trim().to_lowercase();
    let len = value.chars().count();
    if !(2..=32).contains(&len)
        || !value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(ValidationError::EmojiNameInvalid);
    }
    Ok(value)
}

#[cfg(test)]
mod emoji_tests {
    use super::*;

    #[test]
    fn emoji_names_are_normalized_and_validated() {
        assert_eq!(validate_emoji_name("Party_Parrot").unwrap(), "party_parrot");
        assert!(validate_emoji_name("a").is_err());
        assert!(validate_emoji_name("bad name").is_err());
        assert!(validate_emoji_name("bad-name").is_err());
    }
}
