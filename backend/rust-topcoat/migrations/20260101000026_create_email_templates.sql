-- What admins changed in the emails the server sends (docs/features/emails.md).
-- The emails themselves, their values and built-in texts are in the code
-- (app_domain::emails::catalog); a row exists once an admin saves one.

CREATE TABLE email_templates (
    key        TEXT PRIMARY KEY CHECK (key ~ '^[a-z0-9_]+\.[a-z0-9_]+$'),
    -- Translated: {"en": "...", "bn": "..."}. Both NULL: the built-in text.
    subject    JSONB       CHECK (jsonb_typeof(subject) = 'object'),
    body       JSONB       CHECK (jsonb_typeof(body) = 'object'),
    -- Only read for optional emails, such as the welcome email.
    enabled    BOOLEAN     NOT NULL,
    revision   INTEGER     NOT NULL CHECK (revision > 0),
    updated_at TIMESTAMPTZ NOT NULL,
    updated_by UUID        REFERENCES admins (id) ON DELETE SET NULL,
    CHECK ((subject IS NULL) = (body IS NULL))
);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'emails.view'),
    ('00000000-0000-7000-8000-000000000002', 'emails.manage'),
    ('00000000-0000-7000-8000-000000000003', 'emails.view');
