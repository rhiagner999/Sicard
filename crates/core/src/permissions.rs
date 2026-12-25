//! Role and permission bitflags for Sicard guilds.

use serde::{Deserialize, Serialize};
use std::ops::{BitAnd, BitOr};
use uuid::Uuid;

/// Bitflag set describing what a role or member is allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Permissions(pub u64);

impl Permissions {
    /// View channels and read message history.
    pub const VIEW_CHANNEL: Permissions = Permissions(1 << 0);
    /// Send messages in text channels.
    pub const SEND_MESSAGES: Permissions = Permissions(1 << 1);
    /// Delete or edit messages authored by others.
    pub const MANAGE_MESSAGES: Permissions = Permissions(1 << 2);
    /// Create, edit, and delete channels.
    pub const MANAGE_CHANNELS: Permissions = Permissions(1 << 3);
    /// Edit guild name and settings.
    pub const MANAGE_GUILD: Permissions = Permissions(1 << 4);
    /// Create, edit, assign, and delete roles.
    pub const MANAGE_ROLES: Permissions = Permissions(1 << 5);
    /// Kick members from the guild.
    pub const KICK_MEMBERS: Permissions = Permissions(1 << 6);
    /// Ban members from the guild.
    pub const BAN_MEMBERS: Permissions = Permissions(1 << 7);
    /// Bypass all permission checks.
    pub const ADMINISTRATOR: Permissions = Permissions(1 << 8);
    /// Connect to voice channels.
    pub const CONNECT: Permissions = Permissions(1 << 9);
    /// Speak in voice channels.
    pub const SPEAK: Permissions = Permissions(1 << 10);
    /// Attach files to messages.
    pub const ATTACH_FILES: Permissions = Permissions(1 << 11);

    /// Default permissions granted to the @everyone role.
    pub const EVERYONE: Permissions = Permissions(
        Self::VIEW_CHANNEL.0
            | Self::SEND_MESSAGES.0
            | Self::CONNECT.0
            | Self::SPEAK.0
            | Self::ATTACH_FILES.0,
    );

    /// A permission set with every bit set (used for administrator expansion).
    pub const ALL: Permissions = Permissions(u64::MAX);

    /// Constructs a permission set from raw bits.
    pub fn from_bits(bits: u64) -> Self {
        Self(bits)
    }

    /// Returns the raw bit representation.
    pub fn bits(self) -> u64 {
        self.0
    }

    /// Returns true when every bit in `other` is present in `self`.
    /// Administrators implicitly satisfy any check.
    pub fn contains(self, other: Permissions) -> bool {
        if self.0 & Self::ADMINISTRATOR.0 != 0 {
            return true;
        }
        self.0 & other.0 == other.0
    }

    /// Returns the union of two permission sets.
    pub fn union(self, other: Permissions) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `self` with every bit present in `other` cleared.
    pub fn remove(self, other: Permissions) -> Self {
        Self(self.0 & !other.0)
    }

    /// Returns true if the administrator bit is set.
    pub fn is_administrator(self) -> bool {
        self.0 & Self::ADMINISTRATOR.0 != 0
    }
}

impl BitOr for Permissions {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for Permissions {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl Serialize for Permissions {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Permissions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let bits = u64::deserialize(deserializer)?;
        Ok(Self(bits))
    }
}

/// A guild role carrying a permission set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Role {
    /// Stable role identifier.
    pub id: Uuid,
    /// Guild this role belongs to.
    pub guild_id: Uuid,
    /// Role name.
    pub name: String,
    /// Display color as a packed RGB integer.
    pub color: u32,
    /// Sort position (higher is more prominent).
    pub position: i32,
    /// Permission bitset.
    pub permissions: Permissions,
    /// Whether this is the default @everyone role for the guild.
    pub is_default: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_independence() {
        let bits = [
            Permissions::VIEW_CHANNEL,
            Permissions::SEND_MESSAGES,
            Permissions::MANAGE_MESSAGES,
            Permissions::MANAGE_CHANNELS,
            Permissions::MANAGE_GUILD,
            Permissions::MANAGE_ROLES,
            Permissions::KICK_MEMBERS,
            Permissions::BAN_MEMBERS,
            Permissions::ADMINISTRATOR,
            Permissions::CONNECT,
            Permissions::SPEAK,
            Permissions::ATTACH_FILES,
        ];
        for (i, a) in bits.iter().enumerate() {
            assert_ne!(a.0, 0, "bit {i} must be non-zero");
            for (j, b) in bits.iter().enumerate() {
                if i != j {
                    assert_eq!(a.0 & b.0, 0, "bits {i} and {j} must not overlap");
                    assert_ne!(a.0, b.0);
                }
            }
        }
    }

    #[test]
    fn everyone_contents() {
        let e = Permissions::EVERYONE;
        assert!(e.contains(Permissions::VIEW_CHANNEL));
        assert!(e.contains(Permissions::SEND_MESSAGES));
        assert!(e.contains(Permissions::CONNECT));
        assert!(e.contains(Permissions::SPEAK));
        assert!(e.contains(Permissions::ATTACH_FILES));
        assert!(!e.contains(Permissions::MANAGE_GUILD));
        assert!(!e.contains(Permissions::MANAGE_ROLES));
        assert!(!e.contains(Permissions::ADMINISTRATOR));
        assert!(!e.contains(Permissions::MANAGE_MESSAGES));
    }

    #[test]
    fn union_and_contains() {
        let base = Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES);
        assert!(base.contains(Permissions::VIEW_CHANNEL));
        assert!(base.contains(Permissions::SEND_MESSAGES));
        assert!(!base.contains(Permissions::ATTACH_FILES));

        let combined = base | Permissions::ATTACH_FILES;
        assert!(combined.contains(Permissions::ATTACH_FILES));
        assert_eq!(combined & Permissions::ATTACH_FILES, Permissions::ATTACH_FILES);

        // Administrator bypasses checks.
        let admin = Permissions::ADMINISTRATOR;
        assert!(admin.contains(Permissions::MANAGE_GUILD));
        assert!(admin.contains(Permissions::BAN_MEMBERS));
    }

    #[test]
    fn remove_clears_bits() {
        let p = Permissions::VIEW_CHANNEL
            | Permissions::SEND_MESSAGES
            | Permissions::MANAGE_MESSAGES;
        let removed = p.remove(Permissions::SEND_MESSAGES | Permissions::MANAGE_GUILD);
        assert!(removed.contains(Permissions::VIEW_CHANNEL));
        assert!(removed.contains(Permissions::MANAGE_MESSAGES));
        assert!(!removed.contains(Permissions::SEND_MESSAGES));
        assert!(!removed.contains(Permissions::MANAGE_GUILD));

        // Removing a bit that wasn't set is a no-op.
        assert_eq!(removed.remove(Permissions::CONNECT), removed);
        // Removing from empty is a no-op.
        assert_eq!(Permissions::from_bits(0).remove(Permissions::SEND_MESSAGES), Permissions::from_bits(0));
        // Removing everything yields empty.
        assert_eq!(p.remove(p), Permissions::from_bits(0));
    }

    #[test]
    fn serde_roundtrip() {
        let p = Permissions::EVERYONE | Permissions::MANAGE_MESSAGES;
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, p.bits().to_string());
        let back: Permissions = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p);
    }
}
