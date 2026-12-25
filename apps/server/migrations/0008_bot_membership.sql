-- Bot membership: bots join guilds through their application.

CREATE TABLE IF NOT EXISTS bot_guilds (
    bot_user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    guild_id uuid NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    joined_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (bot_user_id, guild_id)
);
