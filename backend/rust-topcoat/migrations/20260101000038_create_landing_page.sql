-- The landing page written by admins (docs/features/landing-page.md). At most
-- one row; without it the website shows the built-in text. The fields are
-- `LandingContent` in crates/domain/src/landing/model.rs.

CREATE TABLE landing_page (
    only_row   BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (only_row),
    content    JSONB       NOT NULL CHECK (jsonb_typeof(content) = 'object'),
    -- Goes up by one on every save; a save from an older one is refused.
    revision   INTEGER     NOT NULL CHECK (revision >= 1),
    updated_at TIMESTAMPTZ NOT NULL,
    updated_by UUID REFERENCES admins (id) ON DELETE SET NULL
);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'landing.view'),
    ('00000000-0000-7000-8000-000000000002', 'landing.manage'),
    ('00000000-0000-7000-8000-000000000003', 'landing.view');
