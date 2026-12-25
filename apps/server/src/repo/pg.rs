//! Postgres storage backend with runtime `sqlx` queries.

use anyhow::{bail, Context};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sicard_core::{
    Application, Attachment, Channel, ChannelKind, ChannelOverwrite, DmChannel, Friend, FriendStatus,
    Guild, GuildEmoji, GuildSticker, Message, Notification, Permissions, Reaction, ReadState, Role,
    SearchHit, Thread, User, VoiceState, Webhook,
};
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
            include_str!("../../migrations/0005_voice_and_hierarchy.sql"),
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
        is_bot: row.try_get("is_bot").unwrap_or(false),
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

fn map_overwrite(row: &PgRow) -> ChannelOverwrite {
    let allow: i64 = row.get("allow");
    let deny: i64 = row.get("deny");
    ChannelOverwrite {
        id: row.get::<Uuid, _>("id"),
        channel_id: row.get::<Uuid, _>("channel_id"),
        role_id: row.try_get::<Uuid, _>("role_id").ok(),
        user_id: row.try_get::<Uuid, _>("user_id").ok(),
        allow: Permissions::from_bits(allow as u64),
        deny: Permissions::from_bits(deny as u64),
    }
}

fn map_voice_state(row: &PgRow) -> VoiceState {
    VoiceState {
        user_id: row.get::<Uuid, _>("user_id"),
        username: row.get::<String, _>("username"),
        channel_id: row.get::<Uuid, _>("channel_id"),
        muted: row.get::<bool, _>("muted"),
        deafened: row.get::<bool, _>("deafened"),
        joined_at: row.get::<DateTime<Utc>, _>("joined_at"),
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
        let g: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM guilds WHERE id = $1")
            .bind(guild_id)
            .fetch_optional(&self.pool)
            .await?;
        if g.is_none() {
            return Err(RepoError::GuildNotFound.into());
        }
        let rows = sqlx::query(
            "SELECT id, guild_id, name, color, position, permissions, is_default
             FROM roles WHERE guild_id = $1 ORDER BY position ASC, name ASC, id ASC",
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_role).collect())
    }

    async fn create_role(&self, guild_id: Uuid, name: String, color: u32, permissions: Permissions) -> anyhow::Result<Role> {
        let row = sqlx::query(
            "INSERT INTO roles (id, guild_id, name, color, position, permissions, is_default)
             VALUES ($1, $2, $3, $4, $5, $6, FALSE)
             RETURNING id, guild_id, name, color, position, permissions, is_default",
        )
        .bind(Uuid::new_v4())
        .bind(guild_id)
        .bind(&name)
        .bind(color as i32)
        .bind(1_i32)
        .bind(permissions.bits() as i64)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") { anyhow::Error::new(RepoError::GuildNotFound) } else { anyhow::Error::from(err) }
        })?;
        Ok(map_role(&row))
    }

    async fn assign_role(&self, guild_id: Uuid, user_id: Uuid, role_id: Uuid) -> anyhow::Result<()> {
        let role_row = sqlx::query("SELECT id, guild_id FROM roles WHERE id = $1")
            .bind(role_id)
            .fetch_optional(&self.pool)
            .await?;
        let Some(role_row) = role_row else { return Err(RepoError::RoleNotFound.into()); };
        let rg: Uuid = role_row.get("guild_id");
        if rg != guild_id { return Err(RepoError::RoleNotFound.into()); }
        let is_member = self.is_member(guild_id, user_id).await?;
        if !is_member { return Err(RepoError::NotAMember.into()); }
        sqlx::query(
            "INSERT INTO member_roles (guild_id, user_id, role_id) VALUES ($1, $2, $3)
             ON CONFLICT DO NOTHING",
        )
        .bind(guild_id)
        .bind(user_id)
        .bind(role_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn create_attachment(&self, id: Uuid, channel_id: Uuid, uploader_id: Uuid, filename: String, content_type: String, byte_size: i64, storage_path: String) -> anyhow::Result<Attachment> {
        let row = sqlx::query(
            "INSERT INTO attachments (id, channel_id, uploader_id, filename, content_type, byte_size, storage_path)
             VALUES ($1,$2,$3,$4,$5,$6,$7)
             RETURNING id, channel_id, uploader_id, filename, content_type, byte_size, created_at",
        )
        .bind(id).bind(channel_id).bind(uploader_id).bind(&filename).bind(&content_type).bind(byte_size).bind(&storage_path)
        .fetch_one(&self.pool).await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") { anyhow::Error::new(RepoError::ChannelNotFound) } else { anyhow::Error::from(err) }
        })?;
        Ok(map_attachment(&row))
    }

    async fn get_attachment(&self, id: Uuid) -> anyhow::Result<Option<Attachment>> {
        let row = sqlx::query(
            "SELECT id, channel_id, uploader_id, filename, content_type, byte_size, created_at FROM attachments WHERE id = $1",
        ).bind(id).fetch_optional(&self.pool).await?;
        Ok(row.as_ref().map(map_attachment))
    }

    async fn list_attachments_for_channel(&self, channel_id: Uuid) -> anyhow::Result<Vec<Attachment>> {
        let rows = sqlx::query(
            "SELECT id, channel_id, uploader_id, filename, content_type, byte_size, created_at
             FROM attachments WHERE channel_id = $1 ORDER BY created_at ASC, id ASC",
        ).bind(channel_id).fetch_all(&self.pool).await?;
        Ok(rows.iter().map(map_attachment).collect())
    }

    async fn add_reaction(&self, message_id: Uuid, user_id: Uuid, emoji: &str) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO reactions (id, message_id, user_id, emoji) VALUES ($1,$2,$3,$4)
             ON CONFLICT (message_id, user_id, emoji) DO NOTHING",
        )
        .bind(Uuid::new_v4()).bind(message_id).bind(user_id).bind(emoji)
        .execute(&self.pool).await
        .map_err(|err| {
            if is_sqlstate(&err, "23503") { anyhow::Error::new(RepoError::MessageNotFound) } else { anyhow::Error::from(err) }
        })?;
        Ok(())
    }

    async fn remove_reaction(&self, message_id: Uuid, user_id: Uuid, emoji: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM reactions WHERE message_id=$1 AND user_id=$2 AND emoji=$3")
            .bind(message_id).bind(user_id).bind(emoji)
            .execute(&self.pool).await?;
        Ok(())
    }

    async fn list_reactions(&self, message_ids: &[Uuid], viewer_id: Uuid) -> anyhow::Result<std::collections::HashMap<Uuid, Vec<sicard_core::Reaction>>> {
        use std::collections::HashMap;
        let mut out: HashMap<Uuid, Vec<sicard_core::Reaction>> = HashMap::new();
        if message_ids.is_empty() { return Ok(out); }
        let rows = sqlx::query(
            "SELECT message_id, emoji, COUNT(*)::bigint AS count,
                    BOOL_OR(user_id = $2) AS me
             FROM reactions
             WHERE message_id = ANY($1)
             GROUP BY message_id, emoji
             ORDER BY emoji ASC",
        )
        .bind(message_ids).bind(viewer_id)
        .fetch_all(&self.pool).await?;
        for row in rows {
            let mid: Uuid = row.get("message_id");
            let emoji: String = row.get("emoji");
            let count: i64 = row.get("count");
            let me: bool = row.get("me");
            out.entry(mid).or_default().push(sicard_core::Reaction { emoji, count, me });
        }
        for mid in message_ids { out.entry(*mid).or_default(); }
        Ok(out)
    }

    async fn get_message(&self, message_id: Uuid) -> anyhow::Result<Option<Message>> {
        let row = sqlx::query(
            "SELECT m.id, m.channel_id, m.dm_channel_id, m.thread_id, m.author_id, u.username AS author_name, m.content, m.created_at
             FROM messages m JOIN users u ON u.id = m.author_id WHERE m.id = $1",
        )
        .bind(message_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_message))
    }

    async fn send_friend_request(&self, from: Uuid, to_username: &str) -> anyhow::Result<Friend> {
        let to = self.find_user_by_username_public(to_username).await?.ok_or(RepoError::UserNotFound)?;
        if to.id == from { return Err(RepoError::CannotFriendSelf.into()); }
        // check existing either direction
        let existing = sqlx::query(
            "SELECT id, status FROM friendships
             WHERE (requester_id=$1 AND addressee_id=$2) OR (requester_id=$2 AND addressee_id=$1)
             LIMIT 1",
        ).bind(from).bind(to.id).fetch_optional(&self.pool).await?;
        if existing.is_some() { return Err(RepoError::FriendRequestExists.into()); }
        sqlx::query(
            "INSERT INTO friendships (id, requester_id, addressee_id, status) VALUES ($1,$2,$3,'pending')",
        ).bind(Uuid::new_v4()).bind(from).bind(to.id).execute(&self.pool).await
        .map_err(|err| if is_sqlstate(&err, "23505") { anyhow::Error::new(RepoError::FriendRequestExists) } else { anyhow::Error::from(err) })?;
        Ok(Friend { user: to, status: sicard_core::FriendStatus::Pending })
    }

    async fn respond_friend_request(&self, to_user: Uuid, from_username: &str, accept: bool) -> anyhow::Result<Option<Friend>> {
        let from = self.find_user_by_username_public(from_username).await?.ok_or(RepoError::UserNotFound)?;
        let row = sqlx::query(
            "SELECT id FROM friendships WHERE requester_id=$1 AND addressee_id=$2 AND status='pending'",
        ).bind(from.id).bind(to_user).fetch_optional(&self.pool).await?;
        let Some(row) = row else { return Err(RepoError::FriendRequestNotFound.into()); };
        let id: Uuid = row.get("id");
        if accept {
            sqlx::query("UPDATE friendships SET status='accepted', responded_at=now() WHERE id=$1").bind(id).execute(&self.pool).await?;
            Ok(Some(Friend { user: from, status: sicard_core::FriendStatus::Accepted }))
        } else {
            sqlx::query("DELETE FROM friendships WHERE id=$1").bind(id).execute(&self.pool).await?;
            Ok(None)
        }
    }

    async fn list_friends(&self, user_id: Uuid) -> anyhow::Result<Vec<Friend>> {
        let rows = sqlx::query(
            "SELECT f.status,
                    u.id as uid, u.username, u.display_name, u.created_at
             FROM friendships f
             JOIN users u ON u.id = CASE WHEN f.requester_id = $1 THEN f.addressee_id ELSE f.requester_id END
             WHERE f.requester_id = $1 OR f.addressee_id = $1
             ORDER BY u.username ASC",
        ).bind(user_id).fetch_all(&self.pool).await?;
        let mut out = Vec::new();
        for row in rows {
            let status_str: String = row.get("status");
            let status = match status_str.as_str() {
                "accepted" => sicard_core::FriendStatus::Accepted,
                "blocked" => sicard_core::FriendStatus::Blocked,
                _ => sicard_core::FriendStatus::Pending,
            };
            let user = User { id: row.get("uid"), username: row.get("username"), display_name: row.get("display_name"), created_at: row.get("created_at"), is_bot: false };
            out.push(Friend { user, status });
        }
        Ok(out)
    }

    async fn remove_friend(&self, user_id: Uuid, other_username: &str) -> anyhow::Result<()> {
        let other = self.find_user_by_username_public(other_username).await?.ok_or(RepoError::UserNotFound)?;
        let res = sqlx::query(
            "DELETE FROM friendships WHERE (requester_id=$1 AND addressee_id=$2) OR (requester_id=$2 AND addressee_id=$1)",
        ).bind(user_id).bind(other.id).execute(&self.pool).await?;
        if res.rows_affected() == 0 { return Err(RepoError::FriendRequestNotFound.into()); }
        Ok(())
    }

    async fn open_dm(&self, user_a: Uuid, other_username: &str) -> anyhow::Result<DmChannel> {
        let other = self.find_user_by_username_public(other_username).await?.ok_or(RepoError::UserNotFound)?;
        if other.id == user_a { return Err(RepoError::CannotDmSelf.into()); }
        // find existing 2-person DM
        let row = sqlx::query(
            "SELECT d.id
             FROM dm_channels d
             JOIN dm_members m1 ON m1.dm_channel_id = d.id AND m1.user_id = $1
             JOIN dm_members m2 ON m2.dm_channel_id = d.id AND m2.user_id = $2
             WHERE (SELECT COUNT(*) FROM dm_members m WHERE m.dm_channel_id = d.id) = 2
             LIMIT 1",
        ).bind(user_a).bind(other.id).fetch_optional(&self.pool).await?;
        let dm_id: Uuid = if let Some(row) = row {
            row.get("id")
        } else {
            let mut tx = self.pool.begin().await?;
            let id = Uuid::new_v4();
            sqlx::query("INSERT INTO dm_channels (id) VALUES ($1)").bind(id).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO dm_members (dm_channel_id, user_id) VALUES ($1,$2)").bind(id).bind(user_a).execute(&mut *tx).await?;
            sqlx::query("INSERT INTO dm_members (dm_channel_id, user_id) VALUES ($1,$2)").bind(id).bind(other.id).execute(&mut *tx).await?;
            tx.commit().await?;
            id
        };
        self.get_dm_channel(dm_id).await
    }

    async fn list_dms(&self, user_id: Uuid) -> anyhow::Result<Vec<DmChannel>> {
        let rows = sqlx::query(
            "SELECT dm_channel_id FROM dm_members WHERE user_id = $1",
        ).bind(user_id).fetch_all(&self.pool).await?;
        let mut out = Vec::new();
        for row in rows {
            let dm_id: Uuid = row.get("dm_channel_id");
            out.push(self.get_dm_channel(dm_id).await?);
        }
        out.sort_by(|a, b| b.last_message_at.cmp(&a.last_message_at).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    async fn dm_member_ids(&self, dm_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let rows = sqlx::query("SELECT user_id FROM dm_members WHERE dm_channel_id = $1")
            .bind(dm_id).fetch_all(&self.pool).await?;
        if rows.is_empty() { return Err(RepoError::DmNotFound.into()); }
        Ok(rows.into_iter().map(|r| r.get::<Uuid,_>("user_id")).collect())
    }

    async fn insert_dm_message(&self, dm_id: Uuid, author_id: Uuid, content: String) -> anyhow::Result<Message> {
        let members = self.dm_member_ids(dm_id).await?;
        if !members.contains(&author_id) { return Err(RepoError::NotADmMember.into()); }
        let row = sqlx::query(
            "WITH inserted AS (
                INSERT INTO messages (id, channel_id, dm_channel_id, thread_id, author_id, content)
                VALUES ($1, NULL, $2, NULL, $3, $4)
                RETURNING id, channel_id, dm_channel_id, thread_id, author_id, content, created_at
             )
             SELECT inserted.id, inserted.channel_id, inserted.dm_channel_id, inserted.thread_id, inserted.author_id,
                    users.username AS author_name, inserted.content, inserted.created_at
             FROM inserted JOIN users ON users.id = inserted.author_id",
        ).bind(Uuid::new_v4()).bind(dm_id).bind(author_id).bind(&content)
        .fetch_one(&self.pool).await?;
        Ok(map_message(&row))
    }

    async fn list_dm_messages(&self, dm_id: Uuid, limit: i64, before: Option<DateTime<Utc>>, viewer_id: Uuid) -> anyhow::Result<Vec<Message>> {
        // ensure exists
        let _ = self.dm_member_ids(dm_id).await?;
        let rows = sqlx::query(
            "SELECT m.id, m.channel_id, m.dm_channel_id, m.thread_id, m.author_id, u.username AS author_name, m.content, m.created_at
             FROM messages m JOIN users u ON u.id = m.author_id
             WHERE m.dm_channel_id = $1 AND ($2::timestamptz IS NULL OR m.created_at < $2)
             ORDER BY m.created_at DESC, m.id DESC LIMIT $3",
        ).bind(dm_id).bind(before).bind(limit.max(0)).fetch_all(&self.pool).await?;
        let mut messages: Vec<Message> = rows.iter().map(map_message).collect();
        let ids: Vec<Uuid> = messages.iter().map(|m| m.id).collect();
        let reactions = self.list_reactions(&ids, viewer_id).await?;
        for m in &mut messages { if let Some(r) = reactions.get(&m.id) { m.reactions = r.clone(); } }
        Ok(messages)
    }

    async fn create_thread(&self, parent_message_id: Uuid, channel_id: Uuid, name: String) -> anyhow::Result<Thread> {
        // validate parent belongs to channel
        let row = sqlx::query("SELECT id, channel_id FROM messages WHERE id=$1").bind(parent_message_id).fetch_optional(&self.pool).await?;
        let Some(row) = row else { return Err(RepoError::MessageNotFound.into()); };
        let msg_channel: Option<Uuid> = row.get::<Option<Uuid>, _>("channel_id");
        if msg_channel != Some(channel_id) { return Err(RepoError::MessageNotFound.into()); }
        // idempotent by parent
        let existing = sqlx::query("SELECT id, parent_message_id, channel_id, name, created_at FROM threads WHERE parent_message_id=$1").bind(parent_message_id).fetch_optional(&self.pool).await?;
        if let Some(r) = existing {
            let id: Uuid = r.get("id");
            return Ok(Thread { id, parent_message_id, channel_id, name: r.get("name"), message_count: self.count_thread_messages(id).await?, created_at: r.get("created_at") });
        }
        let id = Uuid::new_v4();
        let created_at: chrono::DateTime<Utc> = sqlx::query_scalar(
            "INSERT INTO threads (id, parent_message_id, channel_id, name) VALUES ($1,$2,$3,$4) RETURNING created_at",
        )
        .bind(id).bind(parent_message_id).bind(channel_id).bind(&name).fetch_one(&self.pool).await?;
        Ok(Thread { id, parent_message_id, channel_id, name, message_count: 0, created_at })
    }

    async fn list_threads(&self, channel_id: Uuid) -> anyhow::Result<Vec<Thread>> {
        let rows = sqlx::query(
            "SELECT t.id, t.parent_message_id, t.channel_id, t.name, t.created_at, COUNT(m.id)::bigint as message_count
             FROM threads t LEFT JOIN messages m ON m.thread_id = t.id
             WHERE t.channel_id = $1
             GROUP BY t.id, t.parent_message_id, t.channel_id, t.name, t.created_at
             ORDER BY t.created_at ASC, t.id ASC",
        ).bind(channel_id).fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|r| Thread { id: r.get("id"), parent_message_id: r.get("parent_message_id"), channel_id: r.get("channel_id"), name: r.get("name"), message_count: r.get("message_count"), created_at: r.get("created_at") }).collect())
    }

    async fn get_thread(&self, thread_id: Uuid) -> anyhow::Result<Option<Thread>> {
        let row = sqlx::query("SELECT id, parent_message_id, channel_id, name, created_at FROM threads WHERE id=$1").bind(thread_id).fetch_optional(&self.pool).await?;
        let Some(r) = row else { return Ok(None); };
        let id: Uuid = r.get("id");
        Ok(Some(Thread { id, parent_message_id: r.get("parent_message_id"), channel_id: r.get("channel_id"), name: r.get("name"), message_count: self.count_thread_messages(id).await?, created_at: r.get("created_at") }))
    }

    async fn insert_thread_message(&self, thread_id: Uuid, author_id: Uuid, content: String) -> anyhow::Result<Message> {
        let thread = self.get_thread(thread_id).await?.ok_or(RepoError::ThreadNotFound)?;
        let row = sqlx::query(
            "WITH inserted AS (
                INSERT INTO messages (id, channel_id, dm_channel_id, thread_id, author_id, content)
                VALUES ($1, $2, NULL, $3, $4, $5)
                RETURNING id, channel_id, dm_channel_id, thread_id, author_id, content, created_at
             )
             SELECT inserted.id, inserted.channel_id, inserted.dm_channel_id, inserted.thread_id, inserted.author_id,
                    users.username AS author_name, inserted.content, inserted.created_at
             FROM inserted JOIN users ON users.id = inserted.author_id",
        ).bind(Uuid::new_v4()).bind(thread.channel_id).bind(thread_id).bind(author_id).bind(&content)
        .fetch_one(&self.pool).await?;
        Ok(map_message(&row))
    }

    async fn list_thread_messages(&self, thread_id: Uuid, limit: i64, before: Option<DateTime<Utc>>, viewer_id: Uuid) -> anyhow::Result<Vec<Message>> {
        // ensure exists
        let _ = self.get_thread(thread_id).await?.ok_or(RepoError::ThreadNotFound)?;
        let rows = sqlx::query(
            "SELECT m.id, m.channel_id, m.dm_channel_id, m.thread_id, m.author_id, u.username AS author_name, m.content, m.created_at
             FROM messages m JOIN users u ON u.id = m.author_id
             WHERE m.thread_id = $1 AND ($2::timestamptz IS NULL OR m.created_at < $2)
             ORDER BY m.created_at DESC, m.id DESC LIMIT $3",
        ).bind(thread_id).bind(before).bind(limit.max(0)).fetch_all(&self.pool).await?;
        let mut messages: Vec<Message> = rows.iter().map(map_message).collect();
        let ids: Vec<Uuid> = messages.iter().map(|m| m.id).collect();
        let reactions = self.list_reactions(&ids, viewer_id).await?;
        for m in &mut messages { if let Some(r) = reactions.get(&m.id) { m.reactions = r.clone(); } }
        Ok(messages)
    }

    async fn create_notification(&self, user_id: Uuid, kind: &str, payload: serde_json::Value) -> anyhow::Result<Notification> {
        let row = sqlx::query(
            "INSERT INTO notifications (id, user_id, kind, payload) VALUES ($1,$2,$3,$4)
             RETURNING id, kind, payload, created_at, read_at",
        ).bind(Uuid::new_v4()).bind(user_id).bind(kind).bind(&payload).fetch_one(&self.pool).await
        .map_err(|err| if is_sqlstate(&err, "23503") { anyhow::Error::new(RepoError::UserNotFound) } else { anyhow::Error::from(err) })?;
        Ok(Notification { id: row.get("id"), kind: row.get("kind"), payload: row.get("payload"), created_at: row.get("created_at"), read: row.try_get::<DateTime<Utc>,_>("read_at").is_ok() })
    }

    async fn list_notifications(&self, user_id: Uuid, limit: i64) -> anyhow::Result<Vec<Notification>> {
        let rows = sqlx::query(
            "SELECT id, kind, payload, created_at, read_at FROM notifications WHERE user_id=$1 ORDER BY created_at DESC, id DESC LIMIT $2",
        ).bind(user_id).bind(limit.max(0)).fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|r| Notification { id: r.get("id"), kind: r.get("kind"), payload: r.get("payload"), created_at: r.get("created_at"), read: r.try_get::<DateTime<Utc>,_>("read_at").is_ok() }).collect())
    }

    async fn mark_notifications_read(&self, user_id: Uuid, ids: Option<Vec<Uuid>>) -> anyhow::Result<()> {
        match ids {
            Some(ids) if !ids.is_empty() => {
                sqlx::query("UPDATE notifications SET read_at = now() WHERE user_id=$1 AND id = ANY($2) AND read_at IS NULL")
                    .bind(user_id).bind(&ids).execute(&self.pool).await?;
            }
            Some(_) => {}
            None => {
                sqlx::query("UPDATE notifications SET read_at = now() WHERE user_id=$1 AND read_at IS NULL")
                    .bind(user_id).execute(&self.pool).await?;
            }
        }
        Ok(())
    }

    async fn set_last_read(&self, user_id: Uuid, channel_id: Uuid, message_id: Uuid) -> anyhow::Result<()> {
        let msg = self.get_message(message_id).await?.ok_or(RepoError::MessageNotFound)?;
        if msg.channel_id != Some(channel_id) { return Err(RepoError::MessageNotFound.into()); }
        sqlx::query(
            "INSERT INTO read_states (user_id, channel_id, last_read_message_id, updated_at)
             VALUES ($1,$2,$3,now())
             ON CONFLICT (user_id, channel_id) DO UPDATE SET last_read_message_id=EXCLUDED.last_read_message_id, updated_at=now()",
        ).bind(user_id).bind(channel_id).bind(message_id).execute(&self.pool).await
        .map_err(|err| if is_sqlstate(&err, "23503") { anyhow::Error::new(RepoError::ChannelNotFound) } else { anyhow::Error::from(err) })?;
        Ok(())
    }

    async fn list_read_states(&self, user_id: Uuid) -> anyhow::Result<Vec<ReadState>> {
        let rows = sqlx::query("SELECT channel_id, last_read_message_id FROM read_states WHERE user_id=$1")
            .bind(user_id).fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|r| ReadState { channel_id: r.get("channel_id"), last_read_message_id: r.get("last_read_message_id") }).collect())
    }

    async fn search_messages(&self, user_id: Uuid, q: &str, limit: i64, channel_id: Option<Uuid>) -> anyhow::Result<Vec<SearchHit>> {
        let escaped = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let pattern = format!("%{}%", escaped);
        let rows = sqlx::query(
            "SELECT m.id, m.channel_id, m.dm_channel_id, m.thread_id, m.author_id, u.username AS author_name, m.content, m.created_at,
                    COALESCE(c.name, 'DM') as channel_name
             FROM messages m
             JOIN users u ON u.id = m.author_id
             LEFT JOIN channels c ON c.id = m.channel_id
             WHERE LOWER(m.content) LIKE LOWER($1) ESCAPE '\'
               AND (
                    (m.channel_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM channels c2 JOIN guild_members gm ON gm.guild_id = c2.guild_id
                        WHERE c2.id = m.channel_id AND gm.user_id = $2
                    ))
                    OR
                    (m.thread_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM threads t JOIN channels c3 ON c3.id = t.channel_id
                        JOIN guild_members gm ON gm.guild_id = c3.guild_id
                        WHERE t.id = m.thread_id AND gm.user_id = $2
                    ))
                    OR
                    (m.dm_channel_id IS NOT NULL AND EXISTS (
                        SELECT 1 FROM dm_members dm WHERE dm.dm_channel_id = m.dm_channel_id AND dm.user_id = $2
                    ))
               )
               AND ($3::uuid IS NULL OR COALESCE(c.id, (SELECT t.channel_id FROM threads t WHERE t.id = m.thread_id)) = $3)
             ORDER BY m.created_at DESC, m.id DESC
             LIMIT $4",
        ).bind(&pattern).bind(user_id).bind(channel_id).bind(limit.max(0)).fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|r| SearchHit { message: map_message(&r), channel_name: r.get("channel_name") }).collect())
    }

    async fn find_user_by_username_public(&self, username: &str) -> anyhow::Result<Option<User>> {
        let row = sqlx::query("SELECT id, username, display_name, created_at FROM users WHERE username=$1")
            .bind(username).fetch_optional(&self.pool).await?;
        Ok(row.as_ref().map(map_user))
    }

    async fn list_guild_member_ids(&self, guild_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let rows = sqlx::query("SELECT user_id FROM guild_members WHERE guild_id=$1").bind(guild_id).fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|r| r.get::<Uuid,_>("user_id")).collect())
    }

    async fn channel_guild_id(&self, channel_id: Uuid) -> anyhow::Result<Option<Uuid>> {
        let row = sqlx::query("SELECT guild_id FROM channels WHERE id=$1").bind(channel_id).fetch_optional(&self.pool).await?;
        Ok(row.map(|r| r.get::<Uuid,_>("guild_id")))
    }

    async fn list_overwrites(&self, channel_id: Uuid) -> anyhow::Result<Vec<ChannelOverwrite>> {
        let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM channels WHERE id=$1")
            .bind(channel_id).fetch_optional(&self.pool).await?;
        if exists.is_none() {
            return Err(RepoError::ChannelNotFound.into());
        }
        let rows = sqlx::query(
            "SELECT id, channel_id, role_id, user_id, allow, deny
             FROM channel_overwrites WHERE channel_id = $1
             ORDER BY (role_id IS NULL), role_id, user_id, id",
        )
        .bind(channel_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_overwrite).collect())
    }

    async fn upsert_overwrite(
        &self,
        channel_id: Uuid,
        role_id: Option<Uuid>,
        user_id: Option<Uuid>,
        allow: Permissions,
        deny: Permissions,
    ) -> anyhow::Result<ChannelOverwrite> {
        let ch_row = sqlx::query("SELECT id, guild_id FROM channels WHERE id=$1")
            .bind(channel_id).fetch_optional(&self.pool).await?;
        let Some(ch_row) = ch_row else { return Err(RepoError::ChannelNotFound.into()); };
        let guild_id: Uuid = ch_row.get("guild_id");

        if role_id.is_none() && user_id.is_none() {
            return Err(anyhow::anyhow!("overwrite must target a role or a user"));
        }
        if let Some(rid) = role_id {
            let role_row = sqlx::query("SELECT guild_id FROM roles WHERE id=$1")
                .bind(rid).fetch_optional(&self.pool).await?;
            let Some(role_row) = role_row else { return Err(RepoError::RoleNotFound.into()); };
            let rg: Uuid = role_row.get("guild_id");
            if rg != guild_id { return Err(RepoError::RoleNotFound.into()); }
        }
        if let Some(uid) = user_id {
            let u: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM users WHERE id=$1")
                .bind(uid).fetch_optional(&self.pool).await?;
            if u.is_none() { return Err(RepoError::UserNotFound.into()); }
        }

        let row = if let Some(rid) = role_id {
            sqlx::query(
                "INSERT INTO channel_overwrites (id, channel_id, role_id, user_id, allow, deny)
                 VALUES ($1, $2, $3, NULL, $4, $5)
                 ON CONFLICT (channel_id, role_id) WHERE role_id IS NOT NULL
                 DO UPDATE SET allow = EXCLUDED.allow, deny = EXCLUDED.deny
                 RETURNING id, channel_id, role_id, user_id, allow, deny",
            )
            .bind(Uuid::new_v4())
            .bind(channel_id)
            .bind(rid)
            .bind(allow.bits() as i64)
            .bind(deny.bits() as i64)
            .fetch_one(&self.pool)
            .await?
        } else {
            let uid = user_id.ok_or_else(|| anyhow::anyhow!("overwrite must target a role or a user"))?;
            sqlx::query(
                "INSERT INTO channel_overwrites (id, channel_id, role_id, user_id, allow, deny)
                 VALUES ($1, $2, NULL, $3, $4, $5)
                 ON CONFLICT (channel_id, user_id) WHERE user_id IS NOT NULL
                 DO UPDATE SET allow = EXCLUDED.allow, deny = EXCLUDED.deny
                 RETURNING id, channel_id, role_id, user_id, allow, deny",
            )
            .bind(Uuid::new_v4())
            .bind(channel_id)
            .bind(uid)
            .bind(allow.bits() as i64)
            .bind(deny.bits() as i64)
            .fetch_one(&self.pool)
            .await?
        };
        Ok(map_overwrite(&row))
    }

    async fn delete_overwrite(&self, channel_id: Uuid, overwrite_id: Uuid) -> anyhow::Result<()> {
        let res = sqlx::query(
            "DELETE FROM channel_overwrites WHERE id = $1 AND channel_id = $2",
        )
        .bind(overwrite_id)
        .bind(channel_id)
        .execute(&self.pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(RepoError::OverwriteNotFound.into());
        }
        Ok(())
    }

    async fn member_role_ids(&self, guild_id: Uuid, user_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        if !self.is_member(guild_id, user_id).await? {
            return Err(RepoError::NotAMember.into());
        }
        let rows = sqlx::query(
            "SELECT mr.role_id, r.is_default
             FROM member_roles mr
             JOIN roles r ON r.id = mr.role_id
             WHERE mr.guild_id = $1 AND mr.user_id = $2
             ORDER BY r.is_default DESC, mr.role_id ASC",
        )
        .bind(guild_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(|r| r.get::<Uuid, _>("role_id")).collect())
    }

    async fn channel_permissions(&self, channel_id: Uuid, user_id: Uuid) -> anyhow::Result<Permissions> {
        let channel = self.get_channel(channel_id).await?.ok_or(RepoError::ChannelNotFound)?;
        if !self.is_member(channel.guild_id, user_id).await? {
            return Err(RepoError::NotAMember.into());
        }
        let role_ids = self.member_role_ids(channel.guild_id, user_id).await?;
        // Base permissions from roles.
        let rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT r.permissions FROM roles r
             JOIN member_roles mr ON mr.role_id = r.id
             WHERE mr.guild_id = $1 AND mr.user_id = $2",
        )
        .bind(channel.guild_id)
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        let mut base = Permissions::from_bits(0);
        for (bits,) in rows {
            base = base.union(Permissions::from_bits(bits as u64));
        }
        let overwrites = self.list_overwrites(channel_id).await?;
        Ok(crate::permissions::effective_permissions(base, &overwrites, user_id, &role_ids))
    }

    async fn set_voice_state(
        &self,
        channel_id: Uuid,
        user_id: Uuid,
        session_id: String,
        muted: bool,
        deafened: bool,
    ) -> anyhow::Result<VoiceState> {
        let channel = self.get_channel(channel_id).await?.ok_or(RepoError::ChannelNotFound)?;
        if channel.kind != ChannelKind::Voice {
            return Err(anyhow::anyhow!("channel is not a voice channel"));
        }
        if !self.is_member(channel.guild_id, user_id).await? {
            return Err(RepoError::NotAMember.into());
        }
        let user = self.find_user(user_id).await?.ok_or(RepoError::UserNotFound)?;
        let row = sqlx::query(
            "INSERT INTO voice_states (id, channel_id, user_id, session_id, muted, deafened, joined_at)
             VALUES ($1, $2, $3, $4, $5, $6, now())
             ON CONFLICT (user_id) DO UPDATE
             SET channel_id = EXCLUDED.channel_id,
                 session_id = CASE WHEN EXCLUDED.session_id = '' THEN voice_states.session_id ELSE EXCLUDED.session_id END,
                 muted = EXCLUDED.muted,
                 deafened = EXCLUDED.deafened,
                 joined_at = CASE WHEN voice_states.channel_id = EXCLUDED.channel_id THEN voice_states.joined_at ELSE now() END
             RETURNING user_id, channel_id, session_id, muted, deafened, joined_at",
        )
        .bind(Uuid::new_v4())
        .bind(channel_id)
        .bind(user_id)
        .bind(&session_id)
        .bind(muted)
        .bind(deafened)
        .fetch_one(&self.pool)
        .await?;
        Ok(VoiceState {
            user_id: row.get::<Uuid, _>("user_id"),
            username: user.username,
            channel_id: row.get::<Uuid, _>("channel_id"),
            muted: row.get::<bool, _>("muted"),
            deafened: row.get::<bool, _>("deafened"),
            joined_at: row.get::<DateTime<Utc>, _>("joined_at"),
        })
    }

    async fn clear_voice_state(&self, user_id: Uuid) -> anyhow::Result<Option<VoiceState>> {
        let row = sqlx::query(
            "DELETE FROM voice_states WHERE user_id = $1
             RETURNING user_id, channel_id, session_id, muted, deafened, joined_at",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else { return Ok(None); };
        let uid: Uuid = row.get("user_id");
        let username = self
            .find_user(uid)
            .await?
            .map(|u| u.username)
            .unwrap_or_else(|| "unknown".to_owned());
        Ok(Some(VoiceState {
            user_id: uid,
            username,
            channel_id: row.get::<Uuid, _>("channel_id"),
            muted: row.get::<bool, _>("muted"),
            deafened: row.get::<bool, _>("deafened"),
            joined_at: row.get::<DateTime<Utc>, _>("joined_at"),
        }))
    }

    async fn list_voice_states(&self, channel_id: Uuid) -> anyhow::Result<Vec<VoiceState>> {
        let exists: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM channels WHERE id=$1")
            .bind(channel_id).fetch_optional(&self.pool).await?;
        if exists.is_none() { return Err(RepoError::ChannelNotFound.into()); }
        let rows = sqlx::query(
            "SELECT vs.user_id, u.username, vs.channel_id, vs.muted, vs.deafened, vs.joined_at
             FROM voice_states vs
             JOIN users u ON u.id = vs.user_id
             WHERE vs.channel_id = $1
             ORDER BY vs.joined_at ASC, vs.user_id ASC",
        )
        .bind(channel_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_voice_state).collect())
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
        let mut tx = self.pool.begin().await?;
        let g: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM guilds WHERE id=$1").bind(guild_id).fetch_optional(&mut *tx).await?;
        if g.is_none() { return Err(RepoError::GuildNotFound.into()); }
        let is_member: Option<(i64,)> = sqlx::query_as("SELECT 1::bigint FROM guild_members WHERE guild_id=$1 AND user_id=$2")
            .bind(guild_id).bind(actor_id).fetch_optional(&mut *tx).await?;
        if is_member.is_none() { return Err(RepoError::NotAMember.into()); }

        let target_row = sqlx::query("SELECT id, guild_id, name, color, position, permissions, is_default FROM roles WHERE id=$1")
            .bind(role_id).fetch_optional(&mut *tx).await?;
        let Some(target_row) = target_row else { return Err(RepoError::RoleNotFound.into()); };
        let target = map_role(&target_row);
        if target.guild_id != guild_id { return Err(RepoError::RoleNotFound.into()); }

        // Actor permissions and highest position.
        let perm_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT r.permissions FROM roles r JOIN member_roles mr ON mr.role_id=r.id WHERE mr.guild_id=$1 AND mr.user_id=$2",
        ).bind(guild_id).bind(actor_id).fetch_all(&mut *tx).await?;
        let mut actor_perms = Permissions::from_bits(0);
        for (bits,) in &perm_rows { actor_perms = actor_perms.union(Permissions::from_bits(*bits as u64)); }
        let pos_row: Option<(Option<i32>,)> = sqlx::query_as(
            "SELECT MAX(r.position) FROM roles r JOIN member_roles mr ON mr.role_id=r.id WHERE mr.guild_id=$1 AND mr.user_id=$2",
        ).bind(guild_id).bind(actor_id).fetch_optional(&mut *tx).await?;
        let actor_highest = pos_row.and_then(|r| r.0).unwrap_or(i32::MIN);
        let is_admin = actor_perms.is_administrator();

        if !is_admin {
            if target.position >= actor_highest { return Err(RepoError::HierarchyViolation.into()); }
            if let Some(new_pos) = position {
                if new_pos >= actor_highest { return Err(RepoError::HierarchyViolation.into()); }
            }
            if let Some(new_perms) = permissions {
                if !actor_perms.contains(new_perms) { return Err(RepoError::HierarchyViolation.into()); }
            }
        }

        let new_name = name.unwrap_or(target.name);
        let new_color = color.unwrap_or(target.color);
        let new_perms = permissions.unwrap_or(target.permissions);
        let new_pos = position.unwrap_or(target.position);

        let row = sqlx::query(
            "UPDATE roles SET name=$1, color=$2, permissions=$3, position=$4
             WHERE id=$5 AND guild_id=$6
             RETURNING id, guild_id, name, color, position, permissions, is_default",
        )
        .bind(&new_name)
        .bind(new_color as i32)
        .bind(new_perms.bits() as i64)
        .bind(new_pos)
        .bind(role_id)
        .bind(guild_id)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(map_role(&row))
    }

    async fn delete_role(&self, guild_id: Uuid, actor_id: Uuid, role_id: Uuid) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        let g: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM guilds WHERE id=$1").bind(guild_id).fetch_optional(&mut *tx).await?;
        if g.is_none() { return Err(RepoError::GuildNotFound.into()); }
        let is_member: Option<(i64,)> = sqlx::query_as("SELECT 1::bigint FROM guild_members WHERE guild_id=$1 AND user_id=$2")
            .bind(guild_id).bind(actor_id).fetch_optional(&mut *tx).await?;
        if is_member.is_none() { return Err(RepoError::NotAMember.into()); }

        let target_row = sqlx::query("SELECT id, guild_id, name, color, position, permissions, is_default FROM roles WHERE id=$1")
            .bind(role_id).fetch_optional(&mut *tx).await?;
        let Some(target_row) = target_row else { return Err(RepoError::RoleNotFound.into()); };
        let target = map_role(&target_row);
        if target.guild_id != guild_id { return Err(RepoError::RoleNotFound.into()); }
        if target.is_default { return Err(RepoError::HierarchyViolation.into()); }

        let perm_rows: Vec<(i64,)> = sqlx::query_as(
            "SELECT r.permissions FROM roles r JOIN member_roles mr ON mr.role_id=r.id WHERE mr.guild_id=$1 AND mr.user_id=$2",
        ).bind(guild_id).bind(actor_id).fetch_all(&mut *tx).await?;
        let mut actor_perms = Permissions::from_bits(0);
        for (bits,) in &perm_rows { actor_perms = actor_perms.union(Permissions::from_bits(*bits as u64)); }
        let pos_row: Option<(Option<i32>,)> = sqlx::query_as(
            "SELECT MAX(r.position) FROM roles r JOIN member_roles mr ON mr.role_id=r.id WHERE mr.guild_id=$1 AND mr.user_id=$2",
        ).bind(guild_id).bind(actor_id).fetch_optional(&mut *tx).await?;
        let actor_highest = pos_row.and_then(|r| r.0).unwrap_or(i32::MIN);

        if !actor_perms.is_administrator() && target.position >= actor_highest {
            return Err(RepoError::HierarchyViolation.into());
        }

        // member_roles and channel_overwrites have ON DELETE CASCADE on role_id; removing role is enough.
        sqlx::query("DELETE FROM roles WHERE id=$1 AND guild_id=$2").bind(role_id).bind(guild_id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn create_application(
        &self,
        application: Application,
        client_secret_hash: String,
        bot_token: Option<String>,
    ) -> anyhow::Result<Application> {
        let row = sqlx::query(
            "INSERT INTO applications (id, owner_id, name, description, icon_url, client_id, client_secret_hash, bot_user_id, redirect_uris, bot_token_hash)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
             RETURNING id, owner_id, name, description, icon_url, client_id, bot_user_id, redirect_uris, created_at",
        )
        .bind(application.id)
        .bind(application.owner_id)
        .bind(&application.name)
        .bind(&application.description)
        .bind(&application.icon_url)
        .bind(&application.client_id)
        .bind(&client_secret_hash)
        .bind(application.bot_user_id)
        .bind(&application.redirect_uris)
        .bind(&bot_token)
        .fetch_one(&self.pool)
        .await?;
        Ok(map_application(&row))
    }

    async fn list_applications(&self, owner_id: Uuid) -> anyhow::Result<Vec<Application>> {
        let rows = sqlx::query(
            "SELECT id, owner_id, name, description, icon_url, client_id, bot_user_id, redirect_uris, created_at
             FROM applications WHERE owner_id = $1 ORDER BY created_at ASC",
        )
        .bind(owner_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_application).collect())
    }

    async fn get_application(&self, id: Uuid) -> anyhow::Result<Option<Application>> {
        let row = sqlx::query(
            "SELECT id, owner_id, name, description, icon_url, client_id, bot_user_id, redirect_uris, created_at
             FROM applications WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_application))
    }

    async fn get_application_by_client_id(&self, client_id: &str) -> anyhow::Result<Option<Application>> {
        let row = sqlx::query(
            "SELECT id, owner_id, name, description, icon_url, client_id, bot_user_id, redirect_uris, created_at
             FROM applications WHERE client_id = $1",
        )
        .bind(client_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_application))
    }

    async fn update_application(
        &self,
        id: Uuid,
        name: Option<String>,
        description: Option<String>,
        icon_url: Option<String>,
        redirect_uris: Option<Vec<String>>,
    ) -> anyhow::Result<Application> {
        let row = sqlx::query(
            "UPDATE applications SET
                name = COALESCE($2, name),
                description = COALESCE($3, description),
                icon_url = COALESCE($4, icon_url),
                redirect_uris = COALESCE($5, redirect_uris)
             WHERE id = $1
             RETURNING id, owner_id, name, description, icon_url, client_id, bot_user_id, redirect_uris, created_at",
        )
        .bind(id)
        .bind(name)
        .bind(description)
        .bind(icon_url)
        .bind(redirect_uris)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(RepoError::ApplicationNotFound)?;
        Ok(map_application(&row))
    }

    async fn delete_application(&self, id: Uuid) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM applications WHERE id = $1").bind(id).execute(&self.pool).await?;
        Ok(())
    }

    async fn application_secret_hash(&self, id: Uuid) -> anyhow::Result<Option<String>> {
        let row = sqlx::query("SELECT client_secret_hash FROM applications WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| r.get("client_secret_hash")))
    }

    async fn set_bot_token(&self, application_id: Uuid, token: String) -> anyhow::Result<()> {
        sqlx::query("UPDATE applications SET bot_token_hash = $2 WHERE id = $1")
            .bind(application_id)
            .bind(token)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn find_application_by_bot_token(&self, token: &str) -> anyhow::Result<Option<Application>> {
        let row = sqlx::query(
            "SELECT id, owner_id, name, description, icon_url, client_id, bot_user_id, redirect_uris, created_at
             FROM applications WHERE bot_token_hash = $1",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_application))
    }

    async fn create_webhook(&self, webhook: Webhook) -> anyhow::Result<Webhook> {
        let row = sqlx::query(
            "INSERT INTO webhooks (id, application_id, channel_id, name, token, avatar_url)
             VALUES ($1,$2,$3,$4,$5,$6)
             RETURNING id, application_id, channel_id, name, token, avatar_url, created_at",
        )
        .bind(webhook.id)
        .bind(webhook.application_id)
        .bind(webhook.channel_id)
        .bind(&webhook.name)
        .bind(&webhook.token)
        .bind(&webhook.avatar_url)
        .fetch_one(&self.pool)
        .await?;
        Ok(map_webhook(&row))
    }

    async fn list_webhooks(&self, application_id: Uuid) -> anyhow::Result<Vec<Webhook>> {
        let rows = sqlx::query(
            "SELECT id, application_id, channel_id, name, token, avatar_url, created_at
             FROM webhooks WHERE application_id = $1 ORDER BY created_at ASC",
        )
        .bind(application_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_webhook).collect())
    }

    async fn delete_webhook(&self, id: Uuid, application_id: Uuid) -> anyhow::Result<()> {
        let result = sqlx::query("DELETE FROM webhooks WHERE id = $1 AND application_id = $2")
            .bind(id)
            .bind(application_id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(RepoError::WebhookNotFound.into());
        }
        Ok(())
    }

    async fn find_webhook_by_token(&self, token: &str) -> anyhow::Result<Option<Webhook>> {
        let row = sqlx::query(
            "SELECT id, application_id, channel_id, name, token, avatar_url, created_at
             FROM webhooks WHERE token = $1",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.as_ref().map(map_webhook))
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
        sqlx::query(
            "INSERT INTO oauth_codes (code, application_id, user_id, scopes, redirect_uri, expires_at)
             VALUES ($1,$2,$3,$4,$5,$6)",
        )
        .bind(code)
        .bind(application_id)
        .bind(user_id)
        .bind(scopes)
        .bind(redirect_uri)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn consume_oauth_code(&self, code: &str) -> anyhow::Result<Option<(Uuid, Uuid, Vec<String>, String)>> {
        let row = sqlx::query(
            "DELETE FROM oauth_codes WHERE code = $1 AND expires_at > now()
             RETURNING application_id, user_id, scopes, redirect_uri",
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| {
            (
                r.get::<Uuid, _>("application_id"),
                r.get::<Uuid, _>("user_id"),
                r.get::<Vec<String>, _>("scopes"),
                r.get::<String, _>("redirect_uri"),
            )
        }))
    }

    async fn create_oauth_token(
        &self,
        token: String,
        application_id: Uuid,
        user_id: Uuid,
        scopes: Vec<String>,
        expires_at: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO oauth_tokens (token, application_id, user_id, scopes, expires_at)
             VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(token)
        .bind(application_id)
        .bind(user_id)
        .bind(scopes)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn find_oauth_token(&self, token: &str) -> anyhow::Result<Option<(Uuid, Uuid, Vec<String>)>> {
        let row = sqlx::query(
            "SELECT application_id, user_id, scopes FROM oauth_tokens WHERE token = $1 AND expires_at > now()",
        )
        .bind(token)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| {
            (
                r.get::<Uuid, _>("application_id"),
                r.get::<Uuid, _>("user_id"),
                r.get::<Vec<String>, _>("scopes"),
            )
        }))
    }

    async fn list_bot_guilds(&self, bot_user_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        let rows = sqlx::query("SELECT guild_id FROM bot_guilds WHERE bot_user_id = $1")
            .bind(bot_user_id)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.iter().map(|r| r.get::<Uuid, _>("guild_id")).collect())
    }

    async fn add_bot_to_guild(&self, guild_id: Uuid, bot_user_id: Uuid) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO bot_guilds (bot_user_id, guild_id) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(bot_user_id)
        .bind(guild_id)
        .execute(&self.pool)
        .await?;
        sqlx::query(
            "INSERT INTO guild_members (id, guild_id, user_id) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        )
        .bind(Uuid::new_v4())
        .bind(guild_id)
        .bind(bot_user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn create_bot_user(&self, username: String, display_name: String) -> anyhow::Result<User> {
        let row = sqlx::query(
            "INSERT INTO users (id, username, display_name, password_hash, is_bot)
             VALUES ($1,$2,$3,'',true)
             RETURNING id, username, display_name, created_at, is_bot",
        )
        .bind(Uuid::new_v4())
        .bind(&username)
        .bind(&display_name)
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

    async fn create_emoji(&self, emoji: GuildEmoji) -> anyhow::Result<GuildEmoji> {
        let row = sqlx::query(
            "INSERT INTO guild_emojis (id, guild_id, name, image_url, uploader_id)
             VALUES ($1,$2,$3,$4,$5)
             RETURNING id, guild_id, name, image_url, uploader_id, created_at",
        )
        .bind(emoji.id)
        .bind(emoji.guild_id)
        .bind(&emoji.name)
        .bind(&emoji.image_url)
        .bind(emoji.uploader_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23505") {
                anyhow::Error::new(RepoError::EmojiNameTaken)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_emoji(&row))
    }

    async fn list_emojis(&self, guild_id: Uuid) -> anyhow::Result<Vec<GuildEmoji>> {
        let rows = sqlx::query(
            "SELECT id, guild_id, name, image_url, uploader_id, created_at FROM guild_emojis WHERE guild_id = $1 ORDER BY name",
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_emoji).collect())
    }

    async fn delete_emoji(&self, guild_id: Uuid, emoji_id: Uuid) -> anyhow::Result<()> {
        let result = sqlx::query("DELETE FROM guild_emojis WHERE id = $1 AND guild_id = $2")
            .bind(emoji_id)
            .bind(guild_id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(RepoError::EmojiNotFound.into());
        }
        Ok(())
    }

    async fn create_sticker(&self, sticker: GuildSticker) -> anyhow::Result<GuildSticker> {
        let row = sqlx::query(
            "INSERT INTO guild_stickers (id, guild_id, name, description, image_url, uploader_id)
             VALUES ($1,$2,$3,$4,$5,$6)
             RETURNING id, guild_id, name, description, image_url, uploader_id, created_at",
        )
        .bind(sticker.id)
        .bind(sticker.guild_id)
        .bind(&sticker.name)
        .bind(&sticker.description)
        .bind(&sticker.image_url)
        .bind(sticker.uploader_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            if is_sqlstate(&err, "23505") {
                anyhow::Error::new(RepoError::StickerNameTaken)
            } else {
                anyhow::Error::from(err)
            }
        })?;
        Ok(map_sticker(&row))
    }

    async fn list_stickers(&self, guild_id: Uuid) -> anyhow::Result<Vec<GuildSticker>> {
        let rows = sqlx::query(
            "SELECT id, guild_id, name, description, image_url, uploader_id, created_at FROM guild_stickers WHERE guild_id = $1 ORDER BY name",
        )
        .bind(guild_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(map_sticker).collect())
    }

    async fn delete_sticker(&self, guild_id: Uuid, sticker_id: Uuid) -> anyhow::Result<()> {
        let result = sqlx::query("DELETE FROM guild_stickers WHERE id = $1 AND guild_id = $2")
            .bind(sticker_id)
            .bind(guild_id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(RepoError::StickerNotFound.into());
        }
        Ok(())
    }

    fn backend_name(&self) -> &'static str {
        "postgres"
    }
}

impl PgRepo {
    async fn get_dm_channel(&self, dm_id: Uuid) -> anyhow::Result<DmChannel> {
        let member_rows = sqlx::query(
            "SELECT u.id, u.username, u.display_name, u.created_at
             FROM dm_members dm JOIN users u ON u.id = dm.user_id
             WHERE dm.dm_channel_id = $1 ORDER BY u.username ASC",
        ).bind(dm_id).fetch_all(&self.pool).await?;
        if member_rows.is_empty() { return Err(RepoError::DmNotFound.into()); }
        let members: Vec<User> = member_rows.iter().map(map_user).collect();
        let last: Option<(DateTime<Utc>,)> = sqlx::query_as(
            "SELECT created_at FROM messages WHERE dm_channel_id=$1 ORDER BY created_at DESC LIMIT 1",
        ).bind(dm_id).fetch_optional(&self.pool).await?;
        Ok(DmChannel { id: dm_id, members, last_message_at: last.map(|t| t.0) })
    }

    async fn count_thread_messages(&self, thread_id: Uuid) -> anyhow::Result<i64> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*)::bigint FROM messages WHERE thread_id=$1")
            .bind(thread_id).fetch_one(&self.pool).await?;
        Ok(row.0)
    }
}

fn map_application(row: &PgRow) -> Application {
    Application {
        id: row.get("id"),
        owner_id: row.get("owner_id"),
        name: row.get("name"),
        description: row.get("description"),
        icon_url: row.get("icon_url"),
        client_id: row.get("client_id"),
        bot_user_id: row.get("bot_user_id"),
        redirect_uris: row.get("redirect_uris"),
        created_at: row.get("created_at"),
    }
}

fn map_webhook(row: &PgRow) -> Webhook {
    Webhook {
        id: row.get("id"),
        application_id: row.get("application_id"),
        channel_id: row.get("channel_id"),
        name: row.get("name"),
        token: row.get("token"),
        avatar_url: row.get("avatar_url"),
        created_at: row.get("created_at"),
    }
}

fn map_emoji(row: &PgRow) -> GuildEmoji {
    GuildEmoji {
        id: row.get("id"),
        guild_id: row.get("guild_id"),
        name: row.get("name"),
        image_url: row.get("image_url"),
        uploader_id: row.get("uploader_id"),
        created_at: row.get("created_at"),
    }
}

fn map_sticker(row: &PgRow) -> GuildSticker {
    GuildSticker {
        id: row.get("id"),
        guild_id: row.get("guild_id"),
        name: row.get("name"),
        description: row.get("description"),
        image_url: row.get("image_url"),
        uploader_id: row.get("uploader_id"),
        created_at: row.get("created_at"),
    }
}
