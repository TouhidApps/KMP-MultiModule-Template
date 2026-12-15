-- Notices (docs/features/notices.md): announcements the app shows on its
-- home screen.
--
-- Title and body are translated: {"en": "...", "bn": "..."}; the body is
-- Markdown in the safe subset checked by the app. A notice is live while
-- `active` and `starts_at <= now() < ends_at` (no end: until hidden).
-- `platforms` empty means every platform.

CREATE TABLE notices (
    id         UUID PRIMARY KEY,
    title      JSONB       NOT NULL CHECK (jsonb_typeof(title) = 'object'),
    body       JSONB       NOT NULL CHECK (jsonb_typeof(body) = 'object'),
    image_url  TEXT        CHECK (image_url ~ '^https://\S+$' AND char_length(image_url) <= 500),
    severity   TEXT        NOT NULL CHECK (severity IN ('info', 'warning', 'critical')),
    platforms  TEXT[]      NOT NULL DEFAULT '{}'
               CHECK (platforms <@ ARRAY['android', 'ios', 'desktop', 'web']::TEXT[]),
    starts_at  TIMESTAMPTZ NOT NULL,
    ends_at    TIMESTAMPTZ CHECK (ends_at > starts_at),
    active     BOOLEAN     NOT NULL DEFAULT TRUE,
    revision   INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    updated_by UUID        REFERENCES admins (id) ON DELETE SET NULL
);

-- The admin list (newest first) and the app's "what is live now".
CREATE INDEX notices_newest ON notices (created_at DESC, id DESC);
CREATE INDEX notices_live ON notices (starts_at) WHERE active;

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'notices.view'),
    ('00000000-0000-7000-8000-000000000002', 'notices.manage'),
    ('00000000-0000-7000-8000-000000000003', 'notices.view');
