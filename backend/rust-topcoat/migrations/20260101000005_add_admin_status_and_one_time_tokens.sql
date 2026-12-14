-- Self-service registration (pending accounts), password reset links and
-- password-less sign-in codes.

-- Existing admins stay active. New registrations start as 'pending'.
ALTER TABLE admins
    ADD COLUMN status TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('pending', 'active', 'disabled'));

CREATE INDEX admins_created_at_id_idx ON admins (created_at DESC, id DESC);
CREATE INDEX admin_sessions_admin_id_idx ON admin_sessions (admin_id);

-- Sign-in codes and reset links. Only a SHA-256 hash of the secret is stored.
-- A row is usable while used_at IS NULL and expires_at is in the future.
CREATE TABLE admin_one_time_tokens (
    id              UUID PRIMARY KEY,
    admin_id        UUID        NOT NULL REFERENCES admins (id) ON DELETE CASCADE,
    purpose         TEXT        NOT NULL CHECK (purpose IN ('login_code', 'password_reset')),
    token_hash      BYTEA       NOT NULL CHECK (octet_length(token_hash) = 32),
    expires_at      TIMESTAMPTZ NOT NULL,
    failed_attempts INTEGER     NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
    used_at         TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX admin_one_time_tokens_admin_idx
    ON admin_one_time_tokens (admin_id, purpose, created_at DESC)
    WHERE used_at IS NULL;
CREATE INDEX admin_one_time_tokens_hash_idx
    ON admin_one_time_tokens (token_hash)
    WHERE used_at IS NULL;
CREATE INDEX admin_one_time_tokens_expires_at_idx ON admin_one_time_tokens (expires_at);
