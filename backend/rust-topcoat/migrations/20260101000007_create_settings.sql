-- Runtime settings (docs/features/settings.md).
--
-- Settings are declared in code with their type and default. Only values an
-- admin changed are stored here, as text; the code parses them by type.
-- `settings_state.version` grows on every save, so caches and the app can
-- tell whether anything changed.

CREATE TABLE settings (
    key        TEXT PRIMARY KEY CHECK (key ~ '^[a-z_]+\.[a-z_]+$'),
    value      TEXT        NOT NULL,
    updated_by UUID        REFERENCES admins (id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Exactly one row.
CREATE TABLE settings_state (
    id      BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (id),
    version BIGINT  NOT NULL DEFAULT 0 CHECK (version >= 0)
);
INSERT INTO settings_state DEFAULT VALUES;

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'settings.view'),
    ('00000000-0000-7000-8000-000000000002', 'settings.manage'),
    ('00000000-0000-7000-8000-000000000003', 'settings.view');
