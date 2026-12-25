-- 0006_bot_users.sql: bot users, bot tokens, OAuth2 codes, and developer platform support

ALTER TABLE users ADD COLUMN IF NOT EXISTS is_bot BOOLEAN NOT NULL DEFAULT FALSE;

ALTER TABLE applications ADD COLUMN IF NOT EXISTS bot_token_hash TEXT;
ALTER TABLE applications ADD COLUMN IF NOT EXISTS bot_public_key TEXT;

CREATE INDEX IF NOT EXISTS idx_webhooks_token ON webhooks(token);

-- OAuth2 authorization codes (short-lived, consumed on exchange).
CREATE TABLE IF NOT EXISTS oauth2_codes (
    code           TEXT PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    redirect_uri   TEXT NOT NULL,
    scopes         TEXT[] NOT NULL DEFAULT '{}',
    expires_at     TIMESTAMPTZ NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_oauth2_codes_application_id ON oauth2_codes(application_id);
CREATE INDEX IF NOT EXISTS idx_oauth2_codes_expires_at ON oauth2_codes(expires_at);

-- OAuth2 access tokens (hashed).
CREATE TABLE IF NOT EXISTS oauth2_access_tokens (
    token_hash     TEXT PRIMARY KEY,
    application_id UUID NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    user_id        UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scopes         TEXT[] NOT NULL DEFAULT '{}',
    expires_at     TIMESTAMPTZ NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_oauth2_access_tokens_application_id ON oauth2_access_tokens(application_id);
