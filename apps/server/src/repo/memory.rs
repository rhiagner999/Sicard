//! In-memory storage backend used when `DATABASE_URL` is not configured.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{Attachment, Channel, ChannelKind, Guild, Message, Permissions, Role, User};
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

        // Validate attachments: must exist, belong to same channel, and not already attached.
        let mut attachments: Vec<Attachment> = Vec::new();
        for att_id in attachment_ids {
            let Some(stored) = store.attachments.get(att_id) else {
                return Err(RepoError::AttachmentNotFound.into());
            };
            if stored.attachment.channel_id != channel_id {
                return Err(RepoError::AttachmentNotFound.into());
            }
            // ensure not already used by another message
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
            channel_id,
            author_id,
            author_name: author.user.username.clone(),
            content,
            created_at: now(),
            attachments,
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
                message.channel_id == channel_id
                    && match before {
                        Some(cutoff) => message.created_at < cutoff,
                        None => true,
                    }
            })
            .cloned()
            .collect();
        // populate attachments (they are stored on message but keep consistent)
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

    fn backend_name(&self) -> &'static str {
        "memory"
    }
}
