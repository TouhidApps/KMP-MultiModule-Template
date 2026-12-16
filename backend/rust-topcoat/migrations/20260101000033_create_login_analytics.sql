-- Login analytics (docs/features/login-analytics.md).

-- Every try to sign in, of app users and admins. IP addresses are personal
-- data: the daily login_analytics.cleanup job deletes old rows.
CREATE TABLE sign_in_attempts (
    id         UUID PRIMARY KEY,
    at         TIMESTAMPTZ NOT NULL,
    audience   TEXT        NOT NULL CHECK (audience IN ('app', 'admin')),
    -- `Method`, `Outcome` and `Device` in the code.
    method     TEXT        NOT NULL,
    outcome    TEXT        NOT NULL,
    device     TEXT        NOT NULL,
    -- A fingerprint and "a***@example.com"; never the address itself.
    email_hash BYTEA       CHECK (octet_length(email_hash) = 32),
    email_hint TEXT,
    -- The app user with that email at the time.
    user_id    UUID        REFERENCES app_users (id) ON DELETE CASCADE,
    ip         TEXT,
    user_agent TEXT        CHECK (char_length(user_agent) <= 300)
);

CREATE INDEX sign_in_attempts_audience_at_idx ON sign_in_attempts (audience, at DESC, id DESC);
CREATE INDEX sign_in_attempts_at_idx ON sign_in_attempts (at);
CREATE INDEX sign_in_attempts_email_idx
    ON sign_in_attempts (email_hash, at DESC) WHERE email_hash IS NOT NULL;
CREATE INDEX sign_in_attempts_ip_idx
    ON sign_in_attempts (ip, at DESC) WHERE ip IS NOT NULL;
CREATE INDEX sign_in_attempts_user_idx
    ON sign_in_attempts (user_id) WHERE user_id IS NOT NULL;

-- The new permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'login_analytics.view'),
    ('00000000-0000-7000-8000-000000000003', 'login_analytics.view');
