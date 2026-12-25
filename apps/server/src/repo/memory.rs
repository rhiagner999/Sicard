//! In-memory storage backend used when `DATABASE_URL` is not configured.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{
    Application, Attachment, Channel, ChannelKind, ChannelOverwrite, DmChannel, Friend, FriendStatus,
    Guild, GuildEmoji, GuildSticker, Message, Notification, Permissions, Reaction, ReadState, Role,
    SearchHit, Thread, User, VoiceState, Webhook,
};
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::repo::{Repo, RepoError};

/// Thread-safe, process-local implementation of [`Repo`].
#[derive(Debug, Default)]
pub struct MemoryRepo {
    store: RwLock<Store>,
}

#[derive(Debug, Default)]
struct Store {
    users: HashMap<Uuid, StoredUser>,
    usernames: HashMap<String, Uuid>,
    guilds: HashMap<Uuid, Guild>,
    channels: HashMap<Uuid, Channel>,
    messages: HashMap<Uuid, Message>,
    members: HashMap<(Uuid, Uuid), DateTime<Utc>>, // (guild_id, user_id) -> joined_at
    roles: HashMap<Uuid, Role>,
    member_roles: HashMap<(Uuid, Uuid), Vec<Uuid>>, // (guild_id, user_id) -> role_ids
    attachments: HashMap<Uuid, StoredAttachment>,
    message_attachments: HashMap<Uuid, Vec<Uuid>>, // message_id -> attachment_ids
    friendships: HashMap<Uuid, StoredFriendship>,
    dm_channels: HashMap<Uuid, DmChannelMeta>,
    dm_members: HashMap<Uuid, Vec<Uuid>>, // dm_id -> user_ids
    reactions: HashMap<Uuid, StoredReaction>, // reaction_id -> reaction
    threads: HashMap<Uuid, Thread>,
    read_states: HashMap<(Uuid, Uuid), Uuid>, // (user_id, channel_id) -> last_read_message_id
    notifications: HashMap<Uuid, StoredNotification>,
    channel_overwrites: HashMap<Uuid, sicard_core::ChannelOverwrite>, // overwrite_id -> overwrite
    voice_states: HashMap<Uuid, sicard_core::VoiceState>,             // user_id -> voice state
    applications: HashMap<Uuid, Application>,                         // app_id -> application
    application_secrets: HashMap<Uuid, String>,                       // app_id -> client secret hash
    bot_tokens: HashMap<String, Uuid>,                                // bot token -> app_id
    webhooks: HashMap<Uuid, Webhook>,                                 // webhook_id -> webhook
    oauth_codes: HashMap<String, StoredOAuthCode>,                    // code -> grant
    oauth_tokens: HashMap<String, StoredOAuthToken>,                  // token -> grant
    bot_guilds: HashMap<Uuid, Vec<Uuid>>,                             // bot_user_id -> guild ids
    emojis: HashMap<Uuid, GuildEmoji>,                                // emoji_id -> emoji
    stickers: HashMap<Uuid, GuildSticker>,                            // sticker_id -> sticker
}

#[derive(Debug, Clone)]
struct StoredOAuthCode {
    application_id: Uuid,
    user_id: Uuid,
    scopes: Vec<String>,
    redirect_uri: String,
    expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct StoredOAuthToken {
    application_id: Uuid,
    user_id: Uuid,
    scopes: Vec<String>,
    expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct StoredNotification {
    notification: Notification,
    user_id: Uuid,
}

#[derive(Debug, Clone)]
struct StoredFriendship {
    id: Uuid,
    requester_id: Uuid,
    addressee_id: Uuid,
    status: FriendStatus,
    created_at: DateTime<Utc>,
    responded_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
struct DmChannelMeta {
    id: Uuid,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct StoredReaction {
    id: Uuid,
    message_id: Uuid,
    user_id: Uuid,
    emoji: String,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
struct StoredUser {
    user: User,
    password_hash: String,
}

#[derive(Debug, Clone)]
struct StoredAttachment {
    attachment: Attachment,
    storage_path: String,
}

impl MemoryRepo {
    /// Creates an empty in-memory repository.
    pub fn new() -> Self {
        Self::default()
    }
}

fn now() -> DateTime<Utc> {
    Utc::now()
}

fn normalize_pair(a: Uuid, b: Uuid) -> (Uuid, Uuid) {
    if a < b { (a, b) } else { (b, a) }
}

fn user_from_store(store: &Store, id: Uuid) -> Option<User> {
    store.users.get(&id).map(|s| s.user.clone())
}

fn member_permissions_in_store(store: &Store, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions> {
    if !store.members.contains_key(&(guild_id, user_id)) {
        return Err(RepoError::NotAMember.into());
    }
    let role_ids = store
        .member_roles
        .get(&(guild_id, user_id))
        .cloned()
        .unwrap_or_default();
    let mut perms = Permissions::from_bits(0);
    for rid in role_ids {
        if let Some(role) = store.roles.get(&rid) {
            perms = perms.union(role.permissions);
        }
    }
    Ok(perms)
}

fn highest_role_position_in_store(store: &Store, guild_id: Uuid, user_id: Uuid) -> i32 {
    let role_ids = store
        .member_roles
        .get(&(guild_id, user_id))
        .cloned()
        .unwrap_or_default();
    role_ids
        .into_iter()
        .filter_map(|rid| store.roles.get(&rid))
        .filter(|r| r.guild_id == guild_id)
        .map(|r| r.position)
        .max()
        .unwrap_or(i32::MIN)
}

#[async_trait]
impl Repo for MemoryRepo {
    async fn create_user(
        &self,
        username: String,
        display_name: String,
        password_hash: String,
    ) -> anyhow::Result<User> {
        let mut store = self.store.write().await;
        if store.usernames.contains_key(&username) {
            return Err(RepoError::UsernameTaken.into());
        }
        let user = User {
            id: Uuid::new_v4(),
            is_bot: false,
            username: username.clone(),
            display_name,
            created_at: now(),
        };
        store.usernames.insert(username, user.id);
        store.users.insert(
            user.id,
            StoredUser {
                user: user.clone(),
                password_hash,
            },
        );
        Ok(user)
    }

    async fn find_user_by_username(&self, username: &str) -> anyhow::Result<Option<(User, String)>> {
        let store = self.store.read().await;
        Ok(store
            .usernames
            .get(username)
            .and_then(|id| store.users.get(id))
            .map(|entry| (entry.user.clone(), entry.password_hash.clone())))
    }

    async fn find_user(&self, id: Uuid) -> anyhow::Result<Option<User>> {
        let store = self.store.read().await;
        Ok(store.users.get(&id).map(|entry| entry.user.clone()))
    }

    async fn create_guild(&self, name: String, owner_id: Uuid) -> anyhow::Result<Guild> {
        let mut store = self.store.write().await;
        if !store.users.contains_key(&owner_id) {
            return Err(RepoError::UserNotFound.into());
        }
        let guild = Guild {
            id: Uuid::new_v4(),
            name,
            owner_id,
            created_at: now(),
        };
        store.guilds.insert(guild.id, guild.clone());

        // owner membership
        store.members.insert((guild.id, owner_id), now());

        // @everyone role
        let everyone = Role {
            id: Uuid::new_v4(),
            guild_id: guild.id,
            name: "@everyone".to_owned(),
            color: 0,
            position: 0,
            permissions: Permissions::EVERYONE,
            is_default: true,
        };
        let everyone_id = everyone.id;
        store.roles.insert(everyone.id, everyone);

        // Owner role
        let owner_role = Role {
            id: Uuid::new_v4(),
            guild_id: guild.id,
            name: "Owner".to_owned(),
            color: 0,
            position: 100,
            permissions: Permissions::ADMINISTRATOR,
            is_default: false,
        };
        let owner_role_id = owner_role.id;
        store.roles.insert(owner_role.id, owner_role);

        store
            .member_roles
            .insert((guild.id, owner_id), vec![everyone_id, owner_role_id]);

        // default #general channel
        let channel = Channel {
            id: Uuid::new_v4(),
            guild_id: guild.id,
            name: "general".to_owned(),
            kind: ChannelKind::Text,
            created_at: now(),
        };
        store.channels.insert(channel.id, channel);

        Ok(guild)
    }

    async fn list_guilds(&self, user_id: Uuid) -> anyhow::Result<Vec<Guild>> {
        let store = self.store.read().await;
        let mut guilds: Vec<Guild> = store
            .guilds
            .values()
            .filter(|guild| store.members.contains_key(&(guild.id, user_id)))
            .cloned()
            .collect();
        guilds.sort_by_key(|guild| (guild.created_at, guild.id));
        Ok(guilds)
    }

    async fn create_channel(
        &self,
        guild_id: Uuid,
        name: String,
        kind: ChannelKind,
    ) -> anyhow::Result<Channel> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        let channel = Channel {
            id: Uuid::new_v4(),
            guild_id,
            name,
            kind,
            created_at: now(),
        };
        store.channels.insert(channel.id, channel.clone());
        Ok(channel)
    }

    async fn list_channels(&self, guild_id: Uuid) -> anyhow::Result<Vec<Channel>> {
        let store = self.store.read().await;
        let mut channels: Vec<Channel> = store
            .channels
            .values()
            .filter(|channel| channel.guild_id == guild_id)
            .cloned()
            .collect();
        channels.sort_by_key(|channel| (channel.created_at, channel.id));
        Ok(channels)
    }

    async fn get_channel(&self, id: Uuid) -> anyhow::Result<Option<Channel>> {
        let store = self.store.read().await;
        Ok(store.channels.get(&id).cloned())
    }

    async fn insert_message(
        &self,
        channel_id: Uuid,
        author_id: Uuid,
        content: String,
        attachment_ids: &[Uuid],
    ) -> anyhow::Result<Message> {
        let mut store = self.store.write().await;
        if !store.channels.contains_key(&channel_id) {
            return Err(RepoError::ChannelNotFound.into());
        }
        let Some(author) = store.users.get(&author_id) else {
            return Err(RepoError::UserNotFound.into());
        };

        let mut attachments: Vec<Attachment> = Vec::new();
        for att_id in attachment_ids {
            let Some(stored) = store.attachments.get(att_id) else {
                return Err(RepoError::AttachmentNotFound.into());
            };
            if stored.attachment.channel_id != channel_id {
                return Err(RepoError::AttachmentNotFound.into());
            }
            let already_used = store
                .message_attachments
                .values()
                .any(|ids| ids.contains(att_id));
            if already_used {
                return Err(anyhow::anyhow!("attachment already attached to a message"));
            }
            attachments.push(stored.attachment.clone());
        }

        let message = Message {
            id: Uuid::new_v4(),
            channel_id: Some(channel_id),
            dm_channel_id: None,
            thread_id: None,
            author_id,
            author_name: author.user.username.clone(),
            content,
            created_at: now(),
            attachments,
            reactions: Vec::new(),
        };
        store
            .message_attachments
            .insert(message.id, attachment_ids.to_vec());
        store.messages.insert(message.id, message.clone());
        Ok(message)
    }

    async fn list_messages(
        &self,
        channel_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<Message>> {
        let store = self.store.read().await;
        let mut messages: Vec<Message> = store
            .messages
            .values()
            .filter(|message| {
                message.channel_id == Some(channel_id)
                    && message.thread_id.is_none()
                    && match before {
                        Some(cutoff) => message.created_at < cutoff,
                        None => true,
                    }
            })
            .cloned()
            .collect();
        for msg in &mut messages {
            if let Some(ids) = store.message_attachments.get(&msg.id) {
                let mut atts: Vec<Attachment> = ids
                    .iter()
                    .filter_map(|id| store.attachments.get(id).map(|s| s.attachment.clone()))
                    .collect();
                atts.sort_by_key(|a| (a.created_at, a.id));
                msg.attachments = atts;
            }
        }
        messages.sort_by(|a, b| (b.created_at, b.id).cmp(&(a.created_at, a.id)));
        messages.truncate(limit.max(0) as usize);
        Ok(messages)
    }

    async fn add_member(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        if !store.users.contains_key(&user_id) {
            return Err(RepoError::UserNotFound.into());
        }
        if store.members.contains_key(&(guild_id, user_id)) {
            return Ok(()); // idempotent
        }
        store.members.insert((guild_id, user_id), now());
        // assign default @everyone role
        let everyone_id = store
            .roles
            .values()
            .find(|r| r.guild_id == guild_id && r.is_default)
            .map(|r| r.id);
        let entry = store.member_roles.entry((guild_id, user_id)).or_default();
        if let Some(eid) = everyone_id {
            if !entry.contains(&eid) {
                entry.push(eid);
            }
        }
        Ok(())
    }

    async fn is_member(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<bool> {
        let store = self.store.read().await;
        Ok(store.members.contains_key(&(guild_id, user_id)))
    }

    async fn member_permissions(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions> {
        let store = self.store.read().await;
        if !store.members.contains_key(&(guild_id, user_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let role_ids = store
            .member_roles
            .get(&(guild_id, user_id))
            .cloned()
            .unwrap_or_default();
        let mut perms = Permissions(0);
        for rid in role_ids {
            if let Some(role) = store.roles.get(&rid) {
                perms = perms.union(role.permissions);
            }
        }
        Ok(perms)
    }

    async fn list_roles(&self, guild_id: Uuid) -> anyhow::Result<Vec<Role>> {
        let store = self.store.read().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        let mut roles: Vec<Role> = store
            .roles
            .values()
            .filter(|r| r.guild_id == guild_id)
            .cloned()
            .collect();
        roles.sort_by_key(|r| (r.position, r.name.clone(), r.id));
        Ok(roles)
    }

    async fn create_role(
        &self,
        guild_id: Uuid,
        name: String,
        color: u32,
        permissions: Permissions,
    ) -> anyhow::Result<Role> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        let role = Role {
            id: Uuid::new_v4(),
            guild_id,
            name,
            color,
            position: 1,
            permissions,
            is_default: false,
        };
        store.roles.insert(role.id, role.clone());
        Ok(role)
    }

    async fn assign_role(&self, guild_id: Uuid, user_id: Uuid, role_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        if !store.members.contains_key(&(guild_id, user_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let Some(role) = store.roles.get(&role_id) else {
            return Err(RepoError::RoleNotFound.into());
        };
        if role.guild_id != guild_id {
            return Err(RepoError::RoleNotFound.into());
        }
        let entry = store.member_roles.entry((guild_id, user_id)).or_default();
        if entry.contains(&role_id) {
            return Ok(());
        }
        entry.push(role_id);
        Ok(())
    }

    async fn create_attachment(
        &self,
        id: Uuid,
        channel_id: Uuid,
        uploader_id: Uuid,
        filename: String,
        content_type: String,
        byte_size: i64,
        storage_path: String,
    ) -> anyhow::Result<Attachment> {
        let mut store = self.store.write().await;
        if !store.channels.contains_key(&channel_id) {
            return Err(RepoError::ChannelNotFound.into());
        }
        if !store.users.contains_key(&uploader_id) {
            return Err(RepoError::UserNotFound.into());
        }
        let attachment = Attachment {
            id,
            channel_id,
            uploader_id,
            filename,
            content_type,
            byte_size,
            created_at: now(),
        };
        store.attachments.insert(
            attachment.id,
            StoredAttachment {
                attachment: attachment.clone(),
                storage_path,
            },
        );
        Ok(attachment)
    }

    async fn get_attachment(&self, id: Uuid) -> anyhow::Result<Option<Attachment>> {
        let store = self.store.read().await;
        Ok(store.attachments.get(&id).map(|s| s.attachment.clone()))
    }

    async fn list_attachments_for_channel(&self, channel_id: Uuid) -> anyhow::Result<Vec<Attachment>> {
        let store = self.store.read().await;
        let mut atts: Vec<Attachment> = store
            .attachments
            .values()
            .filter(|s| s.attachment.channel_id == channel_id)
            .map(|s| s.attachment.clone())
            .collect();
        atts.sort_by_key(|a| (a.created_at, a.id));
        Ok(atts)
    }

    async fn add_reaction(&self, message_id: Uuid, user_id: Uuid, emoji: &str) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        if !store.messages.contains_key(&message_id) {
            return Err(RepoError::MessageNotFound.into());
        }
        if !store.users.contains_key(&user_id) {
            return Err(RepoError::UserNotFound.into());
        }
        let exists = store.reactions.values().any(|r| {
            r.message_id == message_id && r.user_id == user_id && r.emoji == emoji
        });
        if !exists {
            let r = StoredReaction {
                id: Uuid::new_v4(),
                message_id,
                user_id,
                emoji: emoji.to_owned(),
                created_at: now(),
            };
            store.reactions.insert(r.id, r);
        }
        Ok(())
    }

    async fn remove_reaction(&self, message_id: Uuid, user_id: Uuid, emoji: &str) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        let id = store
            .reactions
            .values()
            .find(|r| r.message_id == message_id && r.user_id == user_id && r.emoji == emoji)
            .map(|r| r.id);
        if let Some(id) = id {
            store.reactions.remove(&id);
        }
        Ok(())
    }

    async fn list_reactions(
        &self,
        message_ids: &[Uuid],
        viewer_id: Uuid,
    ) -> anyhow::Result<HashMap<Uuid, Vec<Reaction>>> {
        let store = self.store.read().await;
        let mut out: HashMap<Uuid, Vec<Reaction>> = HashMap::new();
        for mid in message_ids {
            let mut by_emoji: HashMap<String, (i64, bool)> = HashMap::new();
            for r in store.reactions.values().filter(|r| &r.message_id == mid) {
                let entry = by_emoji.entry(r.emoji.clone()).or_insert((0, false));
                entry.0 += 1;
                if r.user_id == viewer_id {
                    entry.1 = true;
                }
            }
            let mut list: Vec<Reaction> = by_emoji
                .into_iter()
                .map(|(emoji, (count, me))| Reaction { emoji, count, me })
                .collect();
            list.sort_by(|a, b| a.emoji.cmp(&b.emoji));
            out.insert(*mid, list);
        }
        Ok(out)
    }

    async fn get_message(&self, message_id: Uuid) -> anyhow::Result<Option<Message>> {
        let store = self.store.read().await;
        Ok(store.messages.get(&message_id).cloned())
    }

    async fn send_friend_request(&self, from: Uuid, to_username: &str) -> anyhow::Result<Friend> {
        let mut store = self.store.write().await;
        let to_id = store
            .usernames
            .get(to_username)
            .copied()
            .ok_or(RepoError::UserNotFound)?;
        if to_id == from {
            return Err(RepoError::CannotFriendSelf.into());
        }
        // check existing in either direction
        let existing = store.friendships.values().find(|f| {
            (f.requester_id == from && f.addressee_id == to_id)
                || (f.requester_id == to_id && f.addressee_id == from)
        });
        if let Some(f) = existing {
            if f.status == FriendStatus::Blocked {
                return Err(RepoError::FriendRequestExists.into());
            }
            if f.status == FriendStatus::Accepted || f.status == FriendStatus::Pending {
                return Err(RepoError::FriendRequestExists.into());
            }
        }
        let f = StoredFriendship {
            id: Uuid::new_v4(),
            requester_id: from,
            addressee_id: to_id,
            status: FriendStatus::Pending,
            created_at: now(),
            responded_at: None,
        };
        store.friendships.insert(f.id, f.clone());
        let user = user_from_store(&store, to_id).ok_or(RepoError::UserNotFound)?;
        Ok(Friend { user, status: FriendStatus::Pending })
    }

    async fn respond_friend_request(
        &self,
        to_user: Uuid,
        from_username: &str,
        accept: bool,
    ) -> anyhow::Result<Option<Friend>> {
        let mut store = self.store.write().await;
        let from_id = store
            .usernames
            .get(from_username)
            .copied()
            .ok_or(RepoError::UserNotFound)?;
        let id = store
            .friendships
            .values()
            .find(|f| f.requester_id == from_id && f.addressee_id == to_user && f.status == FriendStatus::Pending)
            .map(|f| f.id)
            .ok_or(RepoError::FriendRequestNotFound)?;
        if accept {
            if let Some(f) = store.friendships.get_mut(&id) {
                f.status = FriendStatus::Accepted;
                f.responded_at = Some(now());
            }
            let user = user_from_store(&store, from_id).ok_or(RepoError::UserNotFound)?;
            Ok(Some(Friend { user, status: FriendStatus::Accepted }))
        } else {
            store.friendships.remove(&id);
            Ok(None)
        }
    }

    async fn list_friends(&self, user_id: Uuid) -> anyhow::Result<Vec<Friend>> {
        let store = self.store.read().await;
        let mut out = Vec::new();
        for f in store.friendships.values() {
            if f.requester_id == user_id {
                if let Some(user) = user_from_store(&store, f.addressee_id) {
                    out.push(Friend { user, status: f.status });
                }
            } else if f.addressee_id == user_id {
                if let Some(user) = user_from_store(&store, f.requester_id) {
                    out.push(Friend { user, status: f.status });
                }
            }
        }
        out.sort_by(|a, b| a.user.username.cmp(&b.user.username));
        Ok(out)
    }

    async fn remove_friend(&self, user_id: Uuid, other_username: &str) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        let other_id = store
            .usernames
            .get(other_username)
            .copied()
            .ok_or(RepoError::UserNotFound)?;
        let ids: Vec<Uuid> = store
            .friendships
            .values()
            .filter(|f| {
                (f.requester_id == user_id && f.addressee_id == other_id)
                    || (f.requester_id == other_id && f.addressee_id == user_id)
            })
            .map(|f| f.id)
            .collect();
        if ids.is_empty() {
            return Err(RepoError::FriendRequestNotFound.into());
        }
        for id in ids {
            store.friendships.remove(&id);
        }
        Ok(())
    }

    async fn open_dm(&self, user_a: Uuid, other_username: &str) -> anyhow::Result<DmChannel> {
        let mut store = self.store.write().await;
        let user_b = store
            .usernames
            .get(other_username)
            .copied()
            .ok_or(RepoError::UserNotFound)?;
        if user_a == user_b {
            return Err(RepoError::CannotDmSelf.into());
        }
        // find existing DM with exactly these 2 members
        let existing = store.dm_channels.keys().copied().find(|dm_id| {
            let members = store.dm_members.get(dm_id);
            match members {
                Some(m) => m.len() == 2 && m.contains(&user_a) && m.contains(&user_b),
                None => false,
            }
        });
        let dm_id = if let Some(id) = existing {
            id
        } else {
            let id = Uuid::new_v4();
            store.dm_channels.insert(id, DmChannelMeta { id, created_at: now() });
            store.dm_members.insert(id, vec![user_a, user_b]);
            id
        };
        let members = store
            .dm_members
            .get(&dm_id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| user_from_store(&store, id))
            .collect();
        let last_message_at = store
            .messages
            .values()
            .filter(|m| m.dm_channel_id == Some(dm_id))
            .map(|m| m.created_at)
            .max();
        Ok(DmChannel { id: dm_id, members, last_message_at })
    }

    async fn list_dms(&self, user_id: Uuid) -> anyhow::Result<Vec<DmChannel>> {
        let store = self.store.read().await;
        let mut out = Vec::new();
        for (dm_id, members) in &store.dm_members {
            if !members.contains(&user_id) {
                continue;
            }
            let member_users = members
                .iter()
                .filter_map(|id| user_from_store(&store, *id))
                .collect();
            let last_message_at = store
                .messages
                .values()
                .filter(|m| m.dm_channel_id == Some(*dm_id))
                .map(|m| m.created_at)
                .max();
            out.push(DmChannel { id: *dm_id, members: member_users, last_message_at });
        }
        out.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    async fn dm_member_ids(&self, dm_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let store = self.store.read().await;
        store.dm_members.get(&dm_id).cloned().ok_or_else(|| RepoError::DmNotFound.into())
    }

    async fn insert_dm_message(&self, dm_id: Uuid, author_id: Uuid, content: String) -> anyhow::Result<Message> {
        let mut store = self.store.write().await;
        let members = store.dm_members.get(&dm_id).cloned().ok_or(RepoError::DmNotFound)?;
        if !members.contains(&author_id) {
            return Err(RepoError::NotADmMember.into());
        }
        let author = store.users.get(&author_id).ok_or(RepoError::UserNotFound)?;
        let message = Message {
            id: Uuid::new_v4(),
            channel_id: None,
            dm_channel_id: Some(dm_id),
            thread_id: None,
            author_id,
            author_name: author.user.username.clone(),
            content,
            created_at: now(),
            attachments: Vec::new(),
            reactions: Vec::new(),
        };
        store.messages.insert(message.id, message.clone());
        Ok(message)
    }

    async fn list_dm_messages(
        &self,
        dm_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
        viewer_id: Uuid,
    ) -> anyhow::Result<Vec<Message>> {
        let store = self.store.read().await;
        if !store.dm_members.contains_key(&dm_id) {
            return Err(RepoError::DmNotFound.into());
        }
        let mut messages: Vec<Message> = store
            .messages
            .values()
            .filter(|m| {
                m.dm_channel_id == Some(dm_id)
                    && match before { Some(c) => m.created_at < c, None => true }
            })
            .cloned()
            .collect();
        messages.sort_by(|a, b| (b.created_at, b.id).cmp(&(a.created_at, a.id)));
        messages.truncate(limit.max(0) as usize);
        let ids: Vec<Uuid> = messages.iter().map(|m| m.id).collect();
        drop(store);
        let reactions = self.list_reactions(&ids, viewer_id).await?;
        for m in &mut messages {
            if let Some(r) = reactions.get(&m.id) { m.reactions = r.clone(); }
        }
        Ok(messages)
    }

    async fn create_thread(&self, parent_message_id: Uuid, channel_id: Uuid, name: String) -> anyhow::Result<Thread> {
        let mut store = self.store.write().await;
        let Some(msg) = store.messages.get(&parent_message_id).cloned() else {
            return Err(RepoError::MessageNotFound.into());
        };
        if msg.channel_id != Some(channel_id) {
            return Err(RepoError::MessageNotFound.into());
        }
        if let Some(t) = store
            .threads
            .values()
            .find(|t| t.parent_message_id == parent_message_id)
            .cloned()
        {
            return Ok(t);
        }
        let thread = Thread {
            id: Uuid::new_v4(),
            parent_message_id,
            channel_id,
            name,
            message_count: 0,
            created_at: now(),
        };
        store.threads.insert(thread.id, thread.clone());
        Ok(thread)
    }

    async fn list_threads(&self, channel_id: Uuid) -> anyhow::Result<Vec<Thread>> {
        let store = self.store.read().await;
        let mut threads: Vec<Thread> = store.threads.values().filter(|t| t.channel_id == channel_id).cloned().collect();
        for t in &mut threads {
            t.message_count = store.messages.values().filter(|m| m.thread_id == Some(t.id)).count() as i64;
        }
        threads.sort_by(|a, b| (a.created_at, a.id).cmp(&(b.created_at, b.id)));
        Ok(threads)
    }

    async fn get_thread(&self, thread_id: Uuid) -> anyhow::Result<Option<Thread>> {
        let store = self.store.read().await;
        let mut t = match store.threads.get(&thread_id).cloned() { Some(t) => t, None => return Ok(None) };
        t.message_count = store.messages.values().filter(|m| m.thread_id == Some(t.id)).count() as i64;
        Ok(Some(t))
    }

    async fn insert_thread_message(&self, thread_id: Uuid, author_id: Uuid, content: String) -> anyhow::Result<Message> {
        let mut store = self.store.write().await;
        let thread = store.threads.get(&thread_id).cloned().ok_or(RepoError::ThreadNotFound)?;
        let author = store.users.get(&author_id).ok_or(RepoError::UserNotFound)?;
        let message = Message {
            id: Uuid::new_v4(),
            channel_id: Some(thread.channel_id),
            dm_channel_id: None,
            thread_id: Some(thread_id),
            author_id,
            author_name: author.user.username.clone(),
            content,
            created_at: now(),
            attachments: Vec::new(),
            reactions: Vec::new(),
        };
        store.messages.insert(message.id, message.clone());
        Ok(message)
    }

    async fn list_thread_messages(
        &self,
        thread_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
        viewer_id: Uuid,
    ) -> anyhow::Result<Vec<Message>> {
        let store = self.store.read().await;
        if !store.threads.contains_key(&thread_id) {
            return Err(RepoError::ThreadNotFound.into());
        }
        let mut messages: Vec<Message> = store
            .messages
            .values()
            .filter(|m| m.thread_id == Some(thread_id) && match before { Some(c) => m.created_at < c, None => true })
            .cloned()
            .collect();
        messages.sort_by(|a, b| (b.created_at, b.id).cmp(&(a.created_at, a.id)));
        messages.truncate(limit.max(0) as usize);
        let ids: Vec<Uuid> = messages.iter().map(|m| m.id).collect();
        drop(store);
        let reactions = self.list_reactions(&ids, viewer_id).await?;
        for m in &mut messages { if let Some(r) = reactions.get(&m.id) { m.reactions = r.clone(); } }
        Ok(messages)
    }

    async fn create_notification(&self, user_id: Uuid, kind: &str, payload: serde_json::Value) -> anyhow::Result<Notification> {
        let mut store = self.store.write().await;
        if !store.users.contains_key(&user_id) { return Err(RepoError::UserNotFound.into()); }
        let n = Notification { id: Uuid::new_v4(), kind: kind.to_owned(), payload, created_at: now(), read: false };
        store.notifications.insert(n.id, StoredNotification { notification: n.clone(), user_id });
        Ok(n)
    }

    async fn list_notifications(&self, user_id: Uuid, limit: i64) -> anyhow::Result<Vec<Notification>> {
        let store = self.store.read().await;
        let mut items: Vec<Notification> = store
            .notifications
            .values()
            .filter(|n| n.user_id == user_id)
            .map(|n| n.notification.clone())
            .collect();
        items.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
        items.truncate(limit.max(0) as usize);
        Ok(items)
    }

    async fn mark_notifications_read(&self, user_id: Uuid, ids: Option<Vec<Uuid>>) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        let ids_set: Option<std::collections::HashSet<Uuid>> = ids.map(|v| v.into_iter().collect());
        for n in store.notifications.values_mut() {
            if n.user_id != user_id { continue; }
            let mark = match &ids_set {
                Some(set) => set.contains(&n.notification.id),
                None => true,
            };
            if mark { n.notification.read = true; }
        }
        Ok(())
    }

    async fn set_last_read(&self, user_id: Uuid, channel_id: Uuid, message_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        if !store.channels.contains_key(&channel_id) { return Err(RepoError::ChannelNotFound.into()); }
        let msg = store.messages.get(&message_id).ok_or(RepoError::MessageNotFound)?;
        if msg.channel_id != Some(channel_id) { return Err(RepoError::MessageNotFound.into()); }
        store.read_states.insert((user_id, channel_id), message_id);
        Ok(())
    }

    async fn list_read_states(&self, user_id: Uuid) -> anyhow::Result<Vec<ReadState>> {
        let store = self.store.read().await;
        let mut out: Vec<ReadState> = store.read_states.iter().filter(|((uid, _), _)| *uid == user_id).map(|((_, cid), mid)| ReadState { channel_id: *cid, last_read_message_id: *mid }).collect();
        out.sort_by_key(|r| r.channel_id);
        Ok(out)
    }

    async fn search_messages(&self, user_id: Uuid, q: &str, limit: i64, channel_id: Option<Uuid>) -> anyhow::Result<Vec<SearchHit>> {
        let store = self.store.read().await;
        let ql = q.to_lowercase();
        let mut hits: Vec<SearchHit> = Vec::new();
        for m in store.messages.values() {
            if !m.content.to_lowercase().contains(&ql) { continue; }
            if let Some(tid) = m.thread_id {
                // Thread messages live in their parent channel.
                let Some(thread) = store.threads.get(&tid) else { continue; };
                let cid = thread.channel_id;
                if let Some(filter) = channel_id { if cid != filter { continue; } }
                let Some(ch) = store.channels.get(&cid) else { continue; };
                if !store.members.contains_key(&(ch.guild_id, user_id)) { continue; }
                hits.push(SearchHit { message: m.clone(), channel_name: ch.name.clone() });
                continue;
            }
            if let Some(cid) = m.channel_id {
                if let Some(filter) = channel_id { if cid != filter { continue; } }
                let Some(ch) = store.channels.get(&cid) else { continue; };
                if !store.members.contains_key(&(ch.guild_id, user_id)) { continue; }
                hits.push(SearchHit { message: m.clone(), channel_name: ch.name.clone() });
            } else if let Some(dm_id) = m.dm_channel_id {
                if channel_id.is_some() { continue; }
                let Some(members) = store.dm_members.get(&dm_id) else { continue; };
                if !members.contains(&user_id) { continue; }
                hits.push(SearchHit { message: m.clone(), channel_name: "DM".to_owned() });
            }
        }
        hits.sort_by(|a, b| (b.message.created_at, b.message.id).cmp(&(a.message.created_at, a.message.id)));
        hits.truncate(limit.max(0) as usize);
        Ok(hits)
    }

    async fn find_user_by_username_public(&self, username: &str) -> anyhow::Result<Option<User>> {
        let store = self.store.read().await;
        Ok(store.usernames.get(username).and_then(|id| store.users.get(id)).map(|s| s.user.clone()))
    }

    async fn list_guild_member_ids(&self, guild_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let store = self.store.read().await;
        Ok(store.members.keys().filter(|(g, _)| *g == guild_id).map(|(_, u)| *u).collect())
    }

    async fn channel_guild_id(&self, channel_id: Uuid) -> anyhow::Result<Option<Uuid>> {
        let store = self.store.read().await;
        Ok(store.channels.get(&channel_id).map(|c| c.guild_id))
    }

    async fn list_overwrites(&self, channel_id: Uuid) -> anyhow::Result<Vec<ChannelOverwrite>> {
        let store = self.store.read().await;
        if !store.channels.contains_key(&channel_id) {
            return Err(RepoError::ChannelNotFound.into());
        }
        let mut out: Vec<ChannelOverwrite> = store
            .channel_overwrites
            .values()
            .filter(|o| o.channel_id == channel_id)
            .cloned()
            .collect();
        out.sort_by_key(|o| (o.role_id.is_none(), o.role_id, o.user_id, o.id));
        Ok(out)
    }

    async fn upsert_overwrite(
        &self,
        channel_id: Uuid,
        role_id: Option<Uuid>,
        user_id: Option<Uuid>,
        allow: Permissions,
        deny: Permissions,
    ) -> anyhow::Result<ChannelOverwrite> {
        let mut store = self.store.write().await;
        if !store.channels.contains_key(&channel_id) {
            return Err(RepoError::ChannelNotFound.into());
        }
        if role_id.is_none() && user_id.is_none() {
            return Err(anyhow::anyhow!("overwrite must target a role or a user"));
        }
        if let Some(rid) = role_id {
            let Some(role) = store.roles.get(&rid) else {
                return Err(RepoError::RoleNotFound.into());
            };
            let channel = store.channels.get(&channel_id).ok_or(RepoError::ChannelNotFound)?;
            if role.guild_id != channel.guild_id {
                return Err(RepoError::RoleNotFound.into());
            }
        }
        if let Some(uid) = user_id {
            if !store.users.contains_key(&uid) {
                return Err(RepoError::UserNotFound.into());
            }
        }

        // Find existing overwrite for the same target.
        let existing_id = store.channel_overwrites.values().find(|o| {
            o.channel_id == channel_id && o.role_id == role_id && o.user_id == user_id
        }).map(|o| o.id);

        let id = existing_id.unwrap_or_else(Uuid::new_v4);
        let overwrite = ChannelOverwrite {
            id,
            channel_id,
            role_id,
            user_id,
            allow,
            deny,
        };
        store.channel_overwrites.insert(id, overwrite.clone());
        Ok(overwrite)
    }

    async fn delete_overwrite(&self, channel_id: Uuid, overwrite_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        let Some(existing) = store.channel_overwrites.get(&overwrite_id) else {
            return Err(RepoError::OverwriteNotFound.into());
        };
        if existing.channel_id != channel_id {
            return Err(RepoError::OverwriteNotFound.into());
        }
        store.channel_overwrites.remove(&overwrite_id);
        Ok(())
    }

    async fn member_role_ids(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let store = self.store.read().await;
        if !store.members.contains_key(&(guild_id, user_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let mut ids = store
            .member_roles
            .get(&(guild_id, user_id))
            .cloned()
            .unwrap_or_default();
        // Order with default (@everyone) role first so permission math can identify it.
        ids.sort_by_key(|rid| {
            let is_default = store.roles.get(rid).map(|r| !r.is_default).unwrap_or(true);
            (is_default, *rid)
        });
        Ok(ids)
    }

    async fn channel_permissions(&self, channel_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions> {
        let store = self.store.read().await;
        let channel = store
            .channels
            .get(&channel_id)
            .cloned()
            .ok_or(RepoError::ChannelNotFound)?;
        if !store.members.contains_key(&(channel.guild_id, user_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let mut role_ids = store
            .member_roles
            .get(&(channel.guild_id, user_id))
            .cloned()
            .unwrap_or_default();
        role_ids.sort_by_key(|rid| {
            let is_default = store.roles.get(rid).map(|r| !r.is_default).unwrap_or(true);
            (is_default, *rid)
        });
        let mut base = Permissions::from_bits(0);
        for rid in &role_ids {
            if let Some(role) = store.roles.get(rid) {
                base = base.union(role.permissions);
            }
        }
        let overwrites: Vec<ChannelOverwrite> = store
            .channel_overwrites
            .values()
            .filter(|o| o.channel_id == channel_id)
            .cloned()
            .collect();
        Ok(crate::permissions::effective_permissions(
            base, &overwrites, user_id, &role_ids,
        ))
    }

    async fn set_voice_state(
        &self,
        channel_id: Uuid,
        user_id: Uuid,
        session_id: String,
        muted: bool,
        deafened: bool,
    ) -> anyhow::Result<VoiceState> {
        let mut store = self.store.write().await;
        let channel = store.channels.get(&channel_id).cloned().ok_or(RepoError::ChannelNotFound)?;
        if channel.kind != ChannelKind::Voice {
            return Err(anyhow::anyhow!("channel is not a voice channel"));
        }
        if !store.members.contains_key(&(channel.guild_id, user_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let username = store
            .users
            .get(&user_id)
            .map(|u| u.user.username.clone())
            .ok_or(RepoError::UserNotFound)?;
        let existing = store.voice_states.get(&user_id).cloned();
        let joined_at = existing
            .as_ref()
            .filter(|vs| vs.channel_id == channel_id)
            .map(|vs| vs.joined_at)
            .unwrap_or_else(now);
        let _session_id = if session_id.is_empty() {
            // Preserve existing session when updating state in the same channel.
            existing
                .as_ref()
                .filter(|vs| vs.channel_id == channel_id)
                .map(|_| session_id.clone())
                .unwrap_or(session_id)
        } else {
            session_id
        };
        let state = VoiceState {
            user_id,
            username,
            channel_id,
            muted,
            deafened,
            joined_at,
        };
        store.voice_states.insert(user_id, state.clone());
        Ok(state)
    }

    async fn clear_voice_state(&self, user_id: Uuid) -> anyhow::Result<Option<VoiceState>> {
        let mut store = self.store.write().await;
        Ok(store.voice_states.remove(&user_id))
    }

    async fn list_voice_states(&self, channel_id: Uuid) -> anyhow::Result<Vec<VoiceState>> {
        let store = self.store.read().await;
        if !store.channels.contains_key(&channel_id) {
            return Err(RepoError::ChannelNotFound.into());
        }
        let mut out: Vec<VoiceState> = store
            .voice_states
            .values()
            .filter(|vs| vs.channel_id == channel_id)
            .cloned()
            .collect();
        out.sort_by_key(|vs| (vs.joined_at, vs.user_id));
        Ok(out)
    }

    async fn update_role(
        &self,
        guild_id: Uuid,
        actor_id: Uuid,
        role_id: Uuid,
        name: Option<String>,
        color: Option<u32>,
        permissions: Option<Permissions>,
        position: Option<i32>,
    ) -> anyhow::Result<Role> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        if !store.members.contains_key(&(guild_id, actor_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let Some(target) = store.roles.get(&role_id).cloned() else {
            return Err(RepoError::RoleNotFound.into());
        };
        if target.guild_id != guild_id {
            return Err(RepoError::RoleNotFound.into());
        }

        let actor_perms = member_permissions_in_store(&store, guild_id, actor_id)?;
        let actor_highest = highest_role_position_in_store(&store, guild_id, actor_id);
        let is_admin = actor_perms.is_administrator();

        if !is_admin {
            if target.position >= actor_highest {
                return Err(RepoError::HierarchyViolation.into());
            }
            if let Some(new_pos) = position {
                if new_pos >= actor_highest {
                    return Err(RepoError::HierarchyViolation.into());
                }
            }
            if let Some(new_perms) = permissions {
                // may only assign permissions the actor themselves holds
                if !actor_perms.contains(new_perms) {
                    return Err(RepoError::HierarchyViolation.into());
                }
            }
        }

        let role = store.roles.get_mut(&role_id).ok_or(RepoError::RoleNotFound)?;
        if let Some(name) = name {
            role.name = name;
        }
        if let Some(color) = color {
            role.color = color;
        }
        if let Some(perms) = permissions {
            role.permissions = perms;
        }
        if let Some(pos) = position {
            role.position = pos;
        }
        Ok(role.clone())
    }

    async fn delete_role(&self, guild_id: Uuid, actor_id: Uuid, role_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        if !store.members.contains_key(&(guild_id, actor_id)) {
            return Err(RepoError::NotAMember.into());
        }
        let Some(target) = store.roles.get(&role_id).cloned() else {
            return Err(RepoError::RoleNotFound.into());
        };
        if target.guild_id != guild_id {
            return Err(RepoError::RoleNotFound.into());
        }
        if target.is_default {
            return Err(RepoError::HierarchyViolation.into());
        }

        let actor_perms = member_permissions_in_store(&store, guild_id, actor_id)?;
        let actor_highest = highest_role_position_in_store(&store, guild_id, actor_id);
        if !actor_perms.is_administrator() && target.position >= actor_highest {
            return Err(RepoError::HierarchyViolation.into());
        }

        store.roles.remove(&role_id);
        // Remove role assignments.
        for (_key, role_ids) in store.member_roles.iter_mut() {
            role_ids.retain(|id| *id != role_id);
        }
        // Remove role overwrites.
        store.channel_overwrites.retain(|_, o| o.role_id != Some(role_id));
        Ok(())
    }

    async fn create_application(
        &self,
        application: Application,
        client_secret_hash: String,
        bot_token: Option<String>,
    ) -> anyhow::Result<Application> {
        let mut store = self.store.write().await;
        store.application_secrets.insert(application.id, client_secret_hash);
        if let Some(token) = bot_token {
            store.bot_tokens.insert(token, application.id);
        }
        store.applications.insert(application.id, application.clone());
        Ok(application)
    }

    async fn list_applications(&self, owner_id: Uuid) -> anyhow::Result<Vec<Application>> {
        let store = self.store.read().await;
        let mut apps: Vec<Application> = store
            .applications
            .values()
            .filter(|app| app.owner_id == owner_id)
            .cloned()
            .collect();
        apps.sort_by_key(|app| app.created_at);
        Ok(apps)
    }

    async fn get_application(&self, id: Uuid) -> anyhow::Result<Option<Application>> {
        let store = self.store.read().await;
        Ok(store.applications.get(&id).cloned())
    }

    async fn get_application_by_client_id(&self, client_id: &str) -> anyhow::Result<Option<Application>> {
        let store = self.store.read().await;
        Ok(store
            .applications
            .values()
            .find(|app| app.client_id == client_id)
            .cloned())
    }

    async fn update_application(
        &self,
        id: Uuid,
        name: Option<String>,
        description: Option<String>,
        icon_url: Option<String>,
        redirect_uris: Option<Vec<String>>,
    ) -> anyhow::Result<Application> {
        let mut store = self.store.write().await;
        let app = store
            .applications
            .get_mut(&id)
            .ok_or(RepoError::ApplicationNotFound)?;
        if let Some(value) = name {
            app.name = value;
        }
        if let Some(value) = description {
            app.description = value;
        }
        if let Some(value) = icon_url {
            app.icon_url = Some(value);
        }
        if let Some(value) = redirect_uris {
            app.redirect_uris = value;
        }
        Ok(app.clone())
    }

    async fn delete_application(&self, id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        store.applications.remove(&id);
        store.application_secrets.remove(&id);
        store.bot_tokens.retain(|_, app| *app != id);
        store.webhooks.retain(|_, hook| hook.application_id != id);
        Ok(())
    }

    async fn application_secret_hash(&self, id: Uuid) -> anyhow::Result<Option<String>> {
        let store = self.store.read().await;
        Ok(store.application_secrets.get(&id).cloned())
    }

    async fn set_bot_token(&self, application_id: Uuid, token: String) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        store.bot_tokens.retain(|_, app| *app != application_id);
        store.bot_tokens.insert(token, application_id);
        Ok(())
    }

    async fn find_application_by_bot_token(&self, token: &str) -> anyhow::Result<Option<Application>> {
        let store = self.store.read().await;
        Ok(store
            .bot_tokens
            .get(token)
            .and_then(|app_id| store.applications.get(app_id))
            .cloned())
    }

    async fn create_webhook(&self, webhook: Webhook) -> anyhow::Result<Webhook> {
        let mut store = self.store.write().await;
        store.webhooks.insert(webhook.id, webhook.clone());
        Ok(webhook)
    }

    async fn list_webhooks(&self, application_id: Uuid) -> anyhow::Result<Vec<Webhook>> {
        let store = self.store.read().await;
        Ok(store
            .webhooks
            .values()
            .filter(|hook| hook.application_id == application_id)
            .cloned()
            .collect())
    }

    async fn delete_webhook(&self, id: Uuid, application_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        match store.webhooks.get(&id) {
            Some(hook) if hook.application_id == application_id => {
                store.webhooks.remove(&id);
                Ok(())
            }
            _ => Err(RepoError::WebhookNotFound.into()),
        }
    }

    async fn find_webhook_by_token(&self, token: &str) -> anyhow::Result<Option<Webhook>> {
        let store = self.store.read().await;
        Ok(store.webhooks.values().find(|hook| hook.token == token).cloned())
    }

    async fn create_oauth_code(
        &self,
        code: String,
        application_id: Uuid,
        user_id: Uuid,
        scopes: Vec<String>,
        redirect_uri: String,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        store.oauth_codes.insert(
            code,
            StoredOAuthCode { application_id, user_id, scopes, redirect_uri, expires_at },
        );
        Ok(())
    }

    async fn consume_oauth_code(&self, code: &str) -> anyhow::Result<Option<(Uuid, Uuid, Vec<String>, String)>> {
        let mut store = self.store.write().await;
        let Some(grant) = store.oauth_codes.remove(code) else {
            return Ok(None);
        };
        if grant.expires_at < now() {
            return Ok(None);
        }
        Ok(Some((grant.application_id, grant.user_id, grant.scopes, grant.redirect_uri)))
    }

    async fn create_oauth_token(
        &self,
        token: String,
        application_id: Uuid,
        user_id: Uuid,
        scopes: Vec<String>,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        store.oauth_tokens.insert(
            token,
            StoredOAuthToken { application_id, user_id, scopes, expires_at },
        );
        Ok(())
    }

    async fn find_oauth_token(&self, token: &str) -> anyhow::Result<Option<(Uuid, Uuid, Vec<String>)>> {
        let store = self.store.read().await;
        Ok(store.oauth_tokens.get(token).and_then(|grant| {
            if grant.expires_at < now() {
                None
            } else {
                Some((grant.application_id, grant.user_id, grant.scopes.clone()))
            }
        }))
    }

    async fn list_bot_guilds(&self, bot_user_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let store = self.store.read().await;
        Ok(store.bot_guilds.get(&bot_user_id).cloned().unwrap_or_default())
    }

    async fn add_bot_to_guild(&self, guild_id: Uuid, bot_user_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        if !store.guilds.contains_key(&guild_id) {
            return Err(RepoError::GuildNotFound.into());
        }
        let entry = store.bot_guilds.entry(bot_user_id).or_default();
        if !entry.contains(&guild_id) {
            entry.push(guild_id);
        }
        store.members.insert((guild_id, bot_user_id), now());
        Ok(())
    }

    async fn create_bot_user(&self, username: String, display_name: String) -> anyhow::Result<User> {
        let mut store = self.store.write().await;
        if store.usernames.contains_key(&username) {
            return Err(RepoError::UsernameTaken.into());
        }
        let user = User {
            id: Uuid::new_v4(),
            username: username.clone(),
            display_name,
            created_at: now(),
            is_bot: true,
        };
        store.usernames.insert(username, user.id);
        store.users.insert(
            user.id,
            StoredUser { user: user.clone(), password_hash: String::new() },
        );
        Ok(user)
    }

    async fn create_emoji(&self, emoji: GuildEmoji) -> anyhow::Result<GuildEmoji> {
        let mut store = self.store.write().await;
        if store
            .emojis
            .values()
            .any(|existing| existing.guild_id == emoji.guild_id && existing.name == emoji.name)
        {
            return Err(RepoError::EmojiNameTaken.into());
        }
        store.emojis.insert(emoji.id, emoji.clone());
        Ok(emoji)
    }

    async fn list_emojis(&self, guild_id: Uuid) -> anyhow::Result<Vec<GuildEmoji>> {
        let store = self.store.read().await;
        Ok(store
            .emojis
            .values()
            .filter(|emoji| emoji.guild_id == guild_id)
            .cloned()
            .collect())
    }

    async fn delete_emoji(&self, guild_id: Uuid, emoji_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        match store.emojis.get(&emoji_id) {
            Some(emoji) if emoji.guild_id == guild_id => {
                store.emojis.remove(&emoji_id);
                Ok(())
            }
            _ => Err(RepoError::EmojiNotFound.into()),
        }
    }

    async fn create_sticker(&self, sticker: GuildSticker) -> anyhow::Result<GuildSticker> {
        let mut store = self.store.write().await;
        if store
            .stickers
            .values()
            .any(|existing| existing.guild_id == sticker.guild_id && existing.name == sticker.name)
        {
            return Err(RepoError::StickerNameTaken.into());
        }
        store.stickers.insert(sticker.id, sticker.clone());
        Ok(sticker)
    }

    async fn list_stickers(&self, guild_id: Uuid) -> anyhow::Result<Vec<GuildSticker>> {
        let store = self.store.read().await;
        Ok(store
            .stickers
            .values()
            .filter(|sticker| sticker.guild_id == guild_id)
            .cloned()
            .collect())
    }

    async fn delete_sticker(&self, guild_id: Uuid, sticker_id: Uuid) -> anyhow::Result<()> {
        let mut store = self.store.write().await;
        match store.stickers.get(&sticker_id) {
            Some(sticker) if sticker.guild_id == guild_id => {
                store.stickers.remove(&sticker_id);
                Ok(())
            }
            _ => Err(RepoError::StickerNotFound.into()),
        }
    }

    fn backend_name(&self) -> &'static str {
        "memory"
    }
}

