//! In-memory storage backend used when `DATABASE_URL` is not configured.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{Channel, ChannelKind, Guild, Message, User};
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
}

#[derive(Debug)]
struct StoredUser {
    user: User,
    password_hash: String,
}

impl MemoryRepo {
    /// Creates an empty in-memory repository.
    pub fn new() -> Self {
        Self::default()
    }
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
            created_at: Utc::now(),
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
            created_at: Utc::now(),
        };
        store.guilds.insert(guild.id, guild.clone());
        Ok(guild)
    }

    async fn list_guilds(&self, user_id: Uuid) -> anyhow::Result<Vec<Guild>> {
        let store = self.store.read().await;
        let mut guilds: Vec<Guild> = store
            .guilds
            .values()
            .filter(|guild| guild.owner_id == user_id)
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
            created_at: Utc::now(),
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
    ) -> anyhow::Result<Message> {
        let mut store = self.store.write().await;
        if !store.channels.contains_key(&channel_id) {
            return Err(RepoError::ChannelNotFound.into());
        }
        let Some(author) = store.users.get(&author_id) else {
            return Err(RepoError::UserNotFound.into());
        };
        let message = Message {
            id: Uuid::new_v4(),
            channel_id,
            author_id,
            author_name: author.user.username.clone(),
            content,
            created_at: Utc::now(),
        };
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
        messages.sort_by(|a, b| (b.created_at, b.id).cmp(&(a.created_at, a.id)));
        messages.truncate(limit.max(0) as usize);
        Ok(messages)
    }

    fn backend_name(&self) -> &'static str {
        "memory"
    }
}
