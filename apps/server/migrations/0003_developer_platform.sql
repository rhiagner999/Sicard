-- 0003_developer_platform.sql: developer platform schema (design only, not implemented)

CREATE TABLE IF NOT EXISTS applications (
    id                 UUID PRIMARY KEY,
    owner_id           UUID NOT NULL REFERENCES users(id),
    name               TEXT NOT NULL,
    description        TEXT NOT NULL DEFAULT '',
    icon_url           TEXT,
    client_id          TEXT NOT NULL UNIQUE,
    client_secret_hash TEXT NOT NULL,
    redirect_uris      TEXT[] NOT NULL DEFAULT '{}',
    bot_user_id        UUID REFERENCES users(id),
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS application_tokens (
    id             UUID PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    kind           TEXT NOT NULL CHECK (kind IN ('bot', 'oauth2')),
    scopes         TEXT[] NOT NULL DEFAULT '{}',
    token_hash     TEXT NOT NULL UNIQUE,
    label          TEXT,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at     TIMESTAMPTZ,
    revoked_at     TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS webhooks (
    id             UUID PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    channel_id     UUID NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    name           TEXT NOT NULL,
    token          TEXT NOT NULL UNIQUE,
    avatar_url     TEXT,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS oauth2_grants (
    id             UUID PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scopes         TEXT[] NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (application_id, user_id)
);

CREATE TABLE IF NOT EXISTS gateway_sessions (
    id             UUID PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at   TIMESTAMPTZ,
    close_code     INT
);

CREATE INDEX IF NOT EXISTS idx_applications_owner_id ON applications(owner_id);
CREATE INDEX IF NOT EXISTS idx_application_tokens_application_id ON application_tokens(application_id);
CREATE INDEX IF NOT EXISTS idx_webhooks_channel_id ON webhooks(channel_id);
CREATE INDEX IF NOT EXISTS idx_oauth2_grants_user_id ON oauth2_grants(user_id);
