-- Two-step sign-in with an authenticator app (docs/features/admin-profile.md).

CREATE TABLE admin_two_factor (
    admin_id       UUID PRIMARY KEY REFERENCES admins (id) ON DELETE CASCADE,
    -- The shared TOTP secret. Needed in clear to check codes, like every
    -- TOTP server; database access must stay restricted.
    secret         BYTEA       NOT NULL CHECK (octet_length(secret) = 20),
    -- NULL while set-up waits for the first code.
    enabled_at     TIMESTAMPTZ,
    -- The last accepted time step: a code works once.
    last_used_step BIGINT,
    created_at     TIMESTAMPTZ NOT NULL
);

CREATE TABLE admin_recovery_codes (
    id        UUID PRIMARY KEY,
    admin_id  UUID        NOT NULL REFERENCES admins (id) ON DELETE CASCADE,
    code_hash BYTEA       NOT NULL CHECK (octet_length(code_hash) = 32),
    used_at   TIMESTAMPTZ
);

CREATE INDEX admin_recovery_codes_admin_idx ON admin_recovery_codes (admin_id) WHERE used_at IS NULL;

-- The pending second step after a correct password.
ALTER TABLE admin_one_time_tokens DROP CONSTRAINT admin_one_time_tokens_purpose_check;
ALTER TABLE admin_one_time_tokens ADD CONSTRAINT admin_one_time_tokens_purpose_check
    CHECK (purpose IN ('login_code', 'password_reset', 'second_step'));
