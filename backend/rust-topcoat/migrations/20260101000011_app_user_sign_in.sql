-- App users sign in to the KMP app through this backend (docs/features/app-auth.md).

-- NULL for accounts that only sign in with emailed codes.
ALTER TABLE app_users ADD COLUMN password_hash TEXT;
ALTER TABLE app_users ADD COLUMN last_sign_in_at TIMESTAMPTZ;

-- One access + refresh token pair; only SHA-256 hashes are stored. A family
-- is every pair from one sign-in: reusing a spent refresh token revokes it.
CREATE TABLE app_user_tokens (
    id                 UUID PRIMARY KEY,
    user_id            UUID        NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
    family_id          UUID        NOT NULL,
    access_hash        BYTEA       NOT NULL UNIQUE CHECK (octet_length(access_hash) = 32),
    refresh_hash       BYTEA       NOT NULL UNIQUE CHECK (octet_length(refresh_hash) = 32),
    access_expires_at  TIMESTAMPTZ NOT NULL,
    refresh_expires_at TIMESTAMPTZ NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL,
    used_at            TIMESTAMPTZ,
    revoked_at         TIMESTAMPTZ
);

CREATE INDEX app_user_tokens_family_idx ON app_user_tokens (family_id);
CREATE INDEX app_user_tokens_user_idx ON app_user_tokens (user_id);
CREATE INDEX app_user_tokens_refresh_expires_idx ON app_user_tokens (refresh_expires_at);

-- Emailed sign-in codes. Not tied to a user: the first right code creates one.
CREATE TABLE app_user_codes (
    id              UUID PRIMARY KEY,
    email           TEXT        NOT NULL CHECK (email = lower(email)),
    code_hash       BYTEA       NOT NULL CHECK (octet_length(code_hash) = 32),
    expires_at      TIMESTAMPTZ NOT NULL,
    failed_attempts INTEGER     NOT NULL DEFAULT 0,
    used_at         TIMESTAMPTZ
);

CREATE INDEX app_user_codes_email_idx ON app_user_codes (email, expires_at DESC) WHERE used_at IS NULL;
CREATE INDEX app_user_codes_expires_idx ON app_user_codes (expires_at);
