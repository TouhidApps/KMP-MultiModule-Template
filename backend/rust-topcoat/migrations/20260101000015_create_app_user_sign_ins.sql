-- App user sign-in history (docs/features/users-admin.md).
--
-- One row per new sign-in (not per token refresh). IP addresses are personal
-- data: the hourly users.cleanup_tokens job deletes rows after 90 days.

CREATE TABLE app_user_sign_ins (
    id         UUID PRIMARY KEY,
    user_id    UUID        NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
    method     TEXT        NOT NULL
               CHECK (method IN ('register', 'password', 'email_code', 'google', 'apple')),
    ip         TEXT,
    user_agent TEXT        CHECK (char_length(user_agent) <= 300),
    at         TIMESTAMPTZ NOT NULL
);

CREATE INDEX app_user_sign_ins_user_at_idx ON app_user_sign_ins (user_id, at DESC, id DESC);
CREATE INDEX app_user_sign_ins_at_idx ON app_user_sign_ins (at);

-- Downloading the user list is its own permission: only the Admin role gets
-- it (the Owner has all already; Viewers do not).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'users.export');
