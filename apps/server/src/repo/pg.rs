//! Postgres storage backend with runtime `sqlx` queries.

use anyhow::{bail, Context};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{Channel, ChannelKind, Guild, Message, User};
use sqlx::{postgres::PgRow, PgPool, Row};
use uuid::Uuid;

use crate::repo::{Repo, RepoError};

/// Postgres-backed implementation of [`Repo`].
#[derive(Debug, Clone)]
pub struct PgRepo {
    pool: PgPool,
}

impl PgRepo {
    /// Connects to Postgres and applies all pending migrations.
    pub async fn connect(url: &str) -> anyhow::Result<Self> {
        let pool = PgPool::connect(url)
            .await
            .with_context(|| "failed to connect to Postgres")?;
        sqlx::raw_sql(include_str!("../../migrations/0001_init.sql"))
            .execute(&pool)
            .await
            .context("failed to apply Postgres migrations")?;
        Ok(Self { pool })
    }
}

/// Returns true when `err` is a Postgres error with SQLSTATE `code`.
fn is_sqlstate(err: &sqlx::Error, code: &str) -> bool {
    err.as_database_error()
        .and_then(|db_err| db_err.code())
        .as_deref()
        == Some(code)
}

fn map_user(row: &PgRow) -> User {
    User {
        id: row.get::<Uuid, _>("id"),
        username: row.get::<String, _>("username"),
        display_name: row.get::<String, _>("display_name"),
        created_at: row.get::<DateTime<Utc>, _>("created_at"),
    }
}

fn map_guild(row: &PgRow) -> Guild {
    Guild {
        id: row.get::<Uuid, _>("id"),
        name: row.get::<String, _>("name"),
        owner_id: row.get::<Uuid, _>("owner_id"),
        created_at: row.get::<DateTime<Utc>, _>("created_at"),
    }
}

fn kind_to_str(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::Text => "text",
        ChannelKind::Voice => "voice",
    }
}

fn kind_from_str(kind: &str) -> anyhow::Result<ChannelKind> {
    match kind {
        "text" => Ok(ChannelKind::Text),
        "voice" => Ok(ChannelKind::Voice),
        other => bail!("unknown channel kind in database: {other}"),
    }
}

fn map_channel(row: &PgRow) -> anyhow::Result<Channel> {
    Ok(Channel {
        id: row.get::<Uuid, _>("id"),
        guild_id: row.get::<Uuid, _>("guild_id"),
        name: row.get::<String, _>("name"),
        kind: kind_from_str(row.get::<String, _>("kind").as_str())?,
        created_at: row.get::<DateTime<Utc>, _>("created_at"),
    })
}

fn map_message(row: &PgRow) -> Message {
    Message {
        id: row.get::<Uuid, _>("id"),
        channel_id: row.get::<Uuid, _>("channel_id"),
        author_id: row.get::<Uuid, _>("author_id"),
        author_name: row.get::<String, _>("author_name"),
        content: row.get::<String, _>("content"),
        created_at: row.get::<DateTime<Utc>, _>("created_at"),
    }
}

#[async_trait]
impl Repo for PgRepo {
    async fn create_user(
        &self,
        username: String,
        display_name: String,
        password_hash: String,
    ) -> anyhow::Result<User> {
        let row = sqlx::query(
            "INSERT INTO users (id, username, display_name, password_hash)
             VALUES ($1, $2, $3, $4)
             RETURNING id, username, display_name, created_at",
        )
        .bind(Uuid::new_v4())
        .bind(&username)
        .bind(&display_name)
        .bind(&password_hash)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23505") {
                anyhow::Error::new(RepoError::UsernameTaken)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_user(&row))
    }

    async fn find_user_by_username(&self, username: &str) -> anyhow::Result<Option<(User, String)>> {
        let row = sqlx::query(
            "SELECT id, username, display_name, password_hash, created_at
             FROM users WHERE username = $1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| {
            let hash = row.get::<String, _>("password_hash");
            (map_user(&row), hash)
        }))
    }

    async fn find_user(&self, id: Uuid) -> anyhow::Result<Option<User>> {
        let row = sqlx::query(
            "SELECT id, username, display_name, created_at FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_user))
    }

    async fn create_guild(&self, name: String, owner_id: Uuid) -> anyhow::Result<Guild> {
        let row = sqlx::query(
            "INSERT INTO guilds (id, name, owner_id)
             VALUES ($1, $2, $3)
             RETURNING id, name, owner_id, created_at",
        )
        .bind(Uuid::new_v4())
        .bind(&name)
        .bind(owner_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::UserNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_guild(&row))
    }

    async fn list_guilds(&self, user_id: Uuid) -> anyhow::Result<Vec<Guild>> {
        let rows = sqlx::query(
            "SELECT id, name, owner_id, created_at
             FROM guilds WHERE owner_id = $1
             ORDER BY created_at ASC, id ASC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_guild).collect())
    }

    async fn create_channel(
        &self,
        guild_id: Uuid,
        name: String,
        kind: ChannelKind,
    ) -> anyhow::Result<Channel> {
        let row = sqlx::query(
            "INSERT INTO channels (id, guild_id, name, kind)
             VALUES ($1, $2, $3, $4)
             RETURNING id, guild_id, name, kind, created_at",
        )
        .bind(Uuid::new_v4())
        .bind(guild_id)
        .bind(&name)
        .bind(kind_to_str(kind))
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::GuildNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        map_channel(&row)
    }

    async fn list_channels(&self, guild_id: Uuid) -> anyhow::Result<Vec<Channel>> {
        let rows = sqlx::query(
            "SELECT id, guild_id, name, kind, created_at
             FROM channels WHERE guild_id = $1
             ORDER BY created_at ASC, id ASC",
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_channel).collect()
    }

    async fn get_channel(&self, id: Uuid) -> anyhow::Result<Option<Channel>> {
        let row = sqlx::query(
            "SELECT id, guild_id, name, kind, created_at FROM channels WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(row) => Ok(Some(map_channel(&row)?)),
            None => Ok(None),
        }
    }

    async fn insert_message(
        &self,
        channel_id: Uuid,
        author_id: Uuid,
        content: String,
    ) -> anyhow::Result<Message> {
        let row = sqlx::query(
            "WITH inserted AS (
                 INSERT INTO messages (id, channel_id, author_id, content)
                 VALUES ($1, $2, $3, $4)
                 RETURNING id, channel_id, author_id, content, created_at
             )
             SELECT inserted.id, inserted.channel_id, inserted.author_id,
                    users.username AS author_name, inserted.content, inserted.created_at
             FROM inserted
             JOIN users ON users.id = inserted.author_id",
        )
        .bind(Uuid::new_v4())
        .bind(channel_id)
        .bind(author_id)
        .bind(&content)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::ChannelNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_message(&row))
    }

    async fn list_messages(
        &self,
        channel_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<Message>> {
        let rows = sqlx::query(
            "SELECT m.id, m.channel_id, m.author_id, u.username AS author_name,
                    m.content, m.created_at
             FROM messages m
             JOIN users u ON u.id = m.author_id
             WHERE m.channel_id = $1
               AND ($2::timestamptz IS NULL OR m.created_at < $2)
             ORDER BY m.created_at DESC, m.id DESC
             LIMIT $3",
        )
        .bind(channel_id)
        .bind(before)
        .bind(limit.max(0))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_message).collect())
    }

    fn backend_name(&self) -> &'static str {
        "postgres"
    }
}
