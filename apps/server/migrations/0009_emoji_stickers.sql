-- Custom emoji and stickers, owned by a guild.

CREATE TABLE IF NOT EXISTS guild_emojis (
    id uuid PRIMARY KEY,
    guild_id uuid NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    name text NOT NULL,
    image_url text NOT NULL,
    uploader_id uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (guild_id, name)
);

CREATE TABLE IF NOT EXISTS guild_stickers (
    id uuid PRIMARY KEY,
    guild_id uuid NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    name text NOT NULL,
    description text NOT NULL DEFAULT '',
    image_url text NOT NULL,
    uploader_id uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (guild_id, name)
);

CREATE INDEX IF NOT EXISTS idx_guild_emojis_guild ON guild_emojis(guild_id);
CREATE INDEX IF NOT EXISTS idx_guild_stickers_guild ON guild_stickers(guild_id);
