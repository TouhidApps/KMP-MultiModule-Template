-- Promo banners (docs/features/banners.md): images the app shows in fixed
-- places, each with an optional link, a priority and a schedule.
--
-- `title` (alt text) and `image_url` are per language: {"en": "...", "bn":
-- "..."}. `link` is `https://…` or `app:route`. A banner is live while
-- `active` and `starts_at <= now() < ends_at` (no end: until hidden).
-- `platforms` empty means every platform. `clicks` is counted by the app
-- and never changed by an admin save.

CREATE TABLE banners (
    id         UUID PRIMARY KEY,
    title      JSONB       NOT NULL CHECK (jsonb_typeof(title) = 'object'),
    image_url  JSONB       NOT NULL CHECK (jsonb_typeof(image_url) = 'object'),
    link       TEXT        CHECK (link ~ '^(https://\S+|app:[a-z0-9][a-z0-9_/-]*)$'
                                  AND char_length(link) <= 500),
    placement  TEXT        NOT NULL CHECK (placement IN ('home_top', 'home_feed', 'more')),
    priority   SMALLINT    NOT NULL DEFAULT 0 CHECK (priority BETWEEN 0 AND 100),
    platforms  TEXT[]      NOT NULL DEFAULT '{}'
               CHECK (platforms <@ ARRAY['android', 'ios', 'desktop', 'web']::TEXT[]),
    starts_at  TIMESTAMPTZ NOT NULL,
    ends_at    TIMESTAMPTZ CHECK (ends_at > starts_at),
    active     BOOLEAN     NOT NULL DEFAULT TRUE,
    clicks     BIGINT      NOT NULL DEFAULT 0 CHECK (clicks >= 0),
    revision   INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    updated_by UUID        REFERENCES admins (id) ON DELETE SET NULL
);

-- The admin list (newest first) and the app's "what is live now".
CREATE INDEX banners_newest ON banners (created_at DESC, id DESC);
CREATE INDEX banners_live ON banners (placement, starts_at) WHERE active;

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'banners.view'),
    ('00000000-0000-7000-8000-000000000002', 'banners.manage'),
    ('00000000-0000-7000-8000-000000000003', 'banners.view');
