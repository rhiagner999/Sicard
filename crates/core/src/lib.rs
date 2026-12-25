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
    /// Identifier of the channel containing this message.
    pub channel_id: Uuid,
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
}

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
    /// Message content is blank.
    #[error("message content must not be empty")]
    EmptyMessage,
    /// Message content exceeds 4000 characters.
    #[error("message content must be at most 4000 characters")]
    MessageTooLong,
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
}
