//! Postgres storage backend with runtime `sqlx` queries.

use anyhow::{bail, Context};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{Attachment, Channel, ChannelKind, Guild, Message, Permissions, Role, User};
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
        // Apply migrations in order.
        for sql in [
            include_str!("../../migrations/0001_init.sql"),
            include_str!("../../migrations/0002_permissions.sql"),
            include_str!("../../migrations/0003_developer_platform.sql"),
            include_str!("../../migrations/0004_social.sql"),
        ] {
            sqlx::raw_sql(sql)
                .execute(&pool)
                .await
                .context("failed to apply Postgres migrations")?;
        }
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

fn map_role(row: &PgRow) -> Role {
    let perms_raw: i64 = row.get("permissions");
    Role {
        id: row.get::<Uuid, _>("id"),
        guild_id: row.get::<Uuid, _>("guild_id"),
        name: row.get::<String, _>("name"),
        color: row.get::<i32, _>("color") as u32,
        position: row.get::<i32, _>("position"),
        permissions: Permissions::from_bits(perms_raw as u64),
        is_default: row.get::<bool, _>("is_default"),
    }
}

fn map_attachment(row: &PgRow) -> Attachment {
    Attachment {
        id: row.get::<Uuid, _>("id"),
        channel_id: row.get::<Uuid, _>("channel_id"),
        uploader_id: row.get::<Uuid, _>("uploader_id"),
        filename: row.get::<String, _>("filename"),
        content_type: row.get::<String, _>("content_type"),
        byte_size: row.get::<i64, _>("byte_size"),
        created_at: row.get::<DateTime<Utc>, _>("created_at"),
    }
}

fn map_message(row: &PgRow) -> Message {
    Message {
        id: row.get::<Uuid, _>("id"),
        channel_id: row.try_get::<Uuid, _>("channel_id").ok(),
        dm_channel_id: row.try_get::<Uuid, _>("dm_channel_id").ok(),
        thread_id: row.try_get::<Uuid, _>("thread_id").ok(),
        author_id: row.get::<Uuid, _>("author_id"),
        author_name: row.get::<String, _>("author_name"),
        content: row.get::<String, _>("content"),
        created_at: row.get::<DateTime<Utc>, _>("created_at"),
        attachments: Vec::new(),
        reactions: Vec::new(),
    }
}

async fn fetch_message_attachments(pool: &PgPool, message_id: Uuid) -> anyhow::Result<Vec<Attachment>> {
    let rows = sqlx::query(
        "SELECT a.id, a.channel_id, a.uploader_id, a.filename, a.content_type, a.byte_size, a.created_at
         FROM attachments a
         JOIN message_attachments ma ON ma.attachment_id = a.id
         WHERE ma.message_id = $1
         ORDER BY a.created_at ASC, a.id ASC",
    )
    .bind(message_id)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(map_attachment).collect())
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
        let mut tx = self.pool.begin().await?;

        let guild_row = sqlx::query(
            "INSERT INTO guilds (id, name, owner_id)
             VALUES ($1, $2, $3)
             RETURNING id, name, owner_id, created_at",
        )
        .bind(Uuid::new_v4())
        .bind(&name)
        .bind(owner_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::UserNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        let guild = map_guild(&guild_row);

        // owner membership
        sqlx::query(
            "INSERT INTO guild_members (id, guild_id, user_id) VALUES ($1, $2, $3)",
        )
        .bind(Uuid::new_v4())
        .bind(guild.id)
        .bind(owner_id)
        .execute(&mut *tx)
        .await?;

        // @everyone role
        let everyone_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO roles (id, guild_id, name, color, position, permissions, is_default)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(everyone_id)
        .bind(guild.id)
        .bind("@everyone")
        .bind(0_i32)
        .bind(0_i32)
        .bind(Permissions::EVERYONE.bits() as i64)
        .bind(true)
        .execute(&mut *tx)
        .await?;

        // Owner role
        let owner_role_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO roles (id, guild_id, name, color, position, permissions, is_default)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(owner_role_id)
        .bind(guild.id)
        .bind("Owner")
        .bind(0_i32)
        .bind(100_i32)
        .bind(Permissions::ADMINISTRATOR.bits() as i64)
        .bind(false)
        .execute(&mut *tx)
        .await?;

        // assign roles to owner
        for role_id in [everyone_id, owner_role_id] {
            sqlx::query(
                "INSERT INTO member_roles (guild_id, user_id, role_id) VALUES ($1, $2, $3)",
            )
            .bind(guild.id)
            .bind(owner_id)
            .bind(role_id)
            .execute(&mut *tx)
            .await?;
        }

        // default #general channel
        sqlx::query(
            "INSERT INTO channels (id, guild_id, name, kind) VALUES ($1, $2, $3, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(guild.id)
        .bind("general")
        .bind("text")
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(guild)
    }

    async fn list_guilds(&self, user_id: Uuid) -> anyhow::Result<Vec<Guild>> {
        let rows = sqlx::query(
            "SELECT g.id, g.name, g.owner_id, g.created_at
             FROM guilds g
             JOIN guild_members gm ON gm.guild_id = g.id
             WHERE gm.user_id = $1
             ORDER BY g.created_at ASC, g.id ASC",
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
        attachment_ids: &[Uuid],
    ) -> anyhow::Result<Message> {
        let mut tx = self.pool.begin().await?;

        // Validate attachments belong to channel and are not already attached.
        let mut attachments: Vec<Attachment> = Vec::new();
        for att_id in attachment_ids {
            let row = sqlx::query(
                "SELECT id, channel_id, uploader_id, filename, content_type, byte_size, created_at
                 FROM attachments WHERE id = $1",
            )
            .bind(att_id)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(row) = row else {
                return Err(RepoError::AttachmentNotFound.into());
            };
            let att = map_attachment(&row);
            if att.channel_id != channel_id {
                return Err(RepoError::AttachmentNotFound.into());
            }
            let used: Option<(Uuid,)> = sqlx::query_as(
                "SELECT message_id FROM message_attachments WHERE attachment_id = $1",
            )
            .bind(att_id)
            .fetch_optional(&mut *tx)
            .await?;
            if used.is_some() {
                return Err(anyhow::anyhow!("attachment already attached to a message"));
            }
            attachments.push(att);
        }

        let row = sqlx::query(
            "WITH inserted AS (
                 INSERT INTO messages (id, channel_id, dm_channel_id, thread_id, author_id, content)
                 VALUES ($1, $2, NULL, NULL, $3, $4)
                 RETURNING id, channel_id, dm_channel_id, thread_id, author_id, content, created_at
             )
             SELECT inserted.id, inserted.channel_id, inserted.dm_channel_id, inserted.thread_id, inserted.author_id,
                    users.username AS author_name, inserted.content, inserted.created_at
             FROM inserted
             JOIN users ON users.id = inserted.author_id",
        )
        .bind(Uuid::new_v4())
        .bind(channel_id)
        .bind(author_id)
        .bind(&content)
        .fetch_one(&mut *tx)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::ChannelNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        let mut message = map_message(&row);

        for att in &attachments {
            sqlx::query(
                "INSERT INTO message_attachments (message_id, attachment_id) VALUES ($1, $2)",
            )
            .bind(message.id)
            .bind(att.id)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        message.attachments = attachments;
        Ok(message)
    }

    async fn list_messages(
        &self,
        channel_id: Uuid,
        limit: i64,
        before: Option<DateTime<Utc>>,
    ) -> anyhow::Result<Vec<Message>> {
        let rows = sqlx::query(
            "SELECT m.id, m.channel_id, m.dm_channel_id, m.thread_id, m.author_id, u.username AS author_name,
                    m.content, m.created_at
             FROM messages m
             JOIN users u ON u.id = m.author_id
             WHERE m.channel_id = $1
               AND m.thread_id IS NULL
               AND ($2::timestamptz IS NULL OR m.created_at < $2)
             ORDER BY m.created_at DESC, m.id DESC
             LIMIT $3",
        )
        .bind(channel_id)
        .bind(before)
        .bind(limit.max(0))
        .fetch_all(&self.pool)
        .await?;

        let mut messages: Vec<Message> = rows.iter().map(map_message).collect();
        for msg in &mut messages {
            msg.attachments = fetch_message_attachments(&self.pool, msg.id).await?;
        }
        Ok(messages)
    }

    async fn add_member(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        // ensure guild and user exist
        let g: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM guilds WHERE id = $1")
            .bind(guild_id)
            .fetch_optional(&mut *tx)
            .await?;
        if g.is_none() {
            return Err(RepoError::GuildNotFound.into());
        }
        let u: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
        if u.is_none() {
            return Err(RepoError::UserNotFound.into());
        }

        let res = sqlx::query(
            "INSERT INTO guild_members (id, guild_id, user_id) VALUES ($1, $2, $3)
             ON CONFLICT (guild_id, user_id) DO NOTHING",
        )
        .bind(Uuid::new_v4())
        .bind(guild_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() > 0 {
            // assign default role
            let row: Option<(Uuid,)> = sqlx::query_as(
                "SELECT id FROM roles WHERE guild_id = $1 AND is_default = TRUE LIMIT 1",
            )
            .bind(guild_id)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((role_id,)) = row {
                sqlx::query(
                    "INSERT INTO member_roles (guild_id, user_id, role_id) VALUES ($1, $2, $3)
                     ON CONFLICT DO NOTHING",
                )
                .bind(guild_id)
                .bind(user_id)
                .bind(role_id)
                .execute(&mut *tx)
                .await?;
            }
        }

        tx.commit().await?;
        Ok(())
    }

    async fn is_member(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<bool> {
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT 1::bigint FROM guild_members WHERE guild_id = $1 AND user_id = $2",
        )
        .bind(guild_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.is_some())
    }

    async fn member_permissions(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions> {
        // ensure member
        let is_member = self.is_member(guild_id, user_id).await?;
        if !is_member {
            return Err(RepoError::NotAMember.into());
        }
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT r.permissions
             FROM roles r
             JOIN member_roles mr ON mr.role_id = r.id
             WHERE mr.guild_id = $1 AND mr.user_id = $2",
        )
        .bind(guild_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        let mut perms = Permissions::from_bits(0);
        for (bits,) in rows {
            perms = perms.union(Permissions::from_bits(bits as u64));
        }
        Ok(perms)
    }

    async fn list_roles(&self, guild_id: Uuid) -> anyhow::Result<Vec<Role>> {
        // ensure guild exists
        let g: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM guilds WHERE id = $1")
            .bind(guild_id)
            .fetch_optional(&self.pool)
            .await?;
        if g.is_none() {
            return Err(RepoError::GuildNotFound.into());
        }
        let rows = sqlx::query(
            "SELECT id, guild_id, name, color, position, permissions, is_default
             FROM roles WHERE guild_id = $1
             ORDER BY position ASC, name ASC, id ASC",
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_role).collect())
    }

    async fn create_role(
        &self,
        guild_id: Uuid,
        name: String,
        color: u32,
        permissions: Permissions,
    ) -> anyhow::Result<Role> {
        let row = sqlx::query(
            "INSERT INTO roles (id, guild_id, name, color, position, permissions, is_default)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id, guild_id, name, color, position, permissions, is_default",
        )
        .bind(Uuid::new_v4())
        .bind(guild_id)
        .bind(&name)
        .bind(color as i32)
        .bind(1_i32)
        .bind(permissions.bits() as i64)
        .bind(false)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::GuildNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_role(&row))
    }

    async fn assign_role(&self, guild_id: Uuid, user_id: Uuid, role_id: Uuid) -> anyhow::Result<()> {
        // validate role belongs to guild
        let role_row: Option<(Uuid,)> =
            sqlx::query_as("SELECT guild_id FROM roles WHERE id = $1")
                .bind(role_id)
                .fetch_optional(&self.pool)
                .await?;
        let Some((rgid,)) = role_row else {
            return Err(RepoError::RoleNotFound.into());
        };
        if rgid != guild_id {
            return Err(RepoError::RoleNotFound.into());
        }
        // ensure member
        let is_member = self.is_member(guild_id, user_id).await?;
        if !is_member {
            return Err(RepoError::NotAMember.into());
        }
        sqlx::query(
            "INSERT INTO member_roles (guild_id, user_id, role_id) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(role_id)
        .execute(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::NotAMember)
            } else {
                anyhow::Error::from(err)
            }
        })?;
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
        let row = sqlx::query(
            "INSERT INTO attachments (id, channel_id, uploader_id, filename, content_type, byte_size, storage_path)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id, channel_id, uploader_id, filename, content_type, byte_size, created_at",
        )
        .bind(id)
        .bind(channel_id)
        .bind(uploader_id)
        .bind(&filename)
        .bind(&content_type)
        .bind(byte_size)
        .bind(&storage_path)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") {
                anyhow::Error::new(RepoError::ChannelNotFound)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_attachment(&row))
    }

    async fn get_attachment(&self, id: Uuid) -> anyhow::Result<Option<Attachment>> {
        let row = sqlx::query(
            "SELECT id, channel_id, uploader_id, filename, content_type, byte_size, created_at
             FROM attachments WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_attachment))
    }

    async fn list_attachments_for_channel(&self, channel_id: Uuid) -> anyhow::Result<Vec<Attachment>> {
        let rows = sqlx::query(
            "SELECT id, channel_id, uploader_id, filename, content_type, byte_size, created_at
             FROM attachments WHERE channel_id = $1
             ORDER BY created_at ASC, id ASC",
        )
        .bind(channel_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_attachment).collect())
    }

    fn backend_name(&self) -> &'static str {
        "postgres"
    }
}
