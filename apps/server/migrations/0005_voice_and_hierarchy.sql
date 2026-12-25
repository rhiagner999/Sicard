-- 0005_voice_and_hierarchy.sql: channel permission overwrites and voice presence

CREATE TABLE IF NOT EXISTS channel_overwrites (
    id         UUID PRIMARY KEY,
    channel_id UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    role_id    UUID REFERENCES roles(id) ON DELETE CASCADE,
    user_id    UUID REFERENCES users(id) ON DELETE CASCADE,
    allow      BIGINT NOT NULL DEFAULT 0,
    deny       BIGINT NOT NULL DEFAULT 0,
    CHECK (role_id IS NOT NULL OR user_id IS NOT NULL)
);

-- One overwrite per (channel, role) and one per (channel, user).
CREATE UNIQUE INDEX IF NOT EXISTS idx_channel_overwrites_channel_role
    ON channel_overwrites(channel_id, role_id) WHERE role_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS idx_channel_overwrites_channel_user
    ON channel_overwrites(channel_id, user_id) WHERE user_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_channel_overwrites_channel_id ON channel_overwrites(channel_id);

CREATE TABLE IF NOT EXISTS voice_states (
    id         UUID PRIMARY KEY,
    channel_id UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL,
    muted      BOOLEAN NOT NULL DEFAULT FALSE,
    deafened   BOOLEAN NOT NULL DEFAULT FALSE,
    joined_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id)
);

CREATE INDEX IF NOT EXISTS idx_voice_states_channel_id ON voice_states(channel_id);
