-- App installs reported by the KMP app (docs/features/devices.md).

CREATE TABLE app_devices (
    id              UUID PRIMARY KEY,
    -- Made by the app once per install and kept in its storage.
    installation_id UUID        NOT NULL UNIQUE,
    -- The signed-in user at the last check-in.
    user_id         UUID        REFERENCES app_users (id) ON DELETE SET NULL,
    platform        TEXT        NOT NULL CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    app_version     TEXT        NOT NULL,
    build           INTEGER     NOT NULL CHECK (build >= 0),
    os_version      TEXT,
    model           TEXT,
    locale          TEXT,
    -- FCM registration token; unique to one install at a time.
    push_token      TEXT        UNIQUE,
    created_at      TIMESTAMPTZ NOT NULL,
    last_seen_at    TIMESTAMPTZ NOT NULL
);

-- Keyset pagination: ORDER BY created_at DESC, id DESC.
CREATE INDEX app_devices_created_at_id_idx ON app_devices (created_at DESC, id DESC);
CREATE INDEX app_devices_user_idx ON app_devices (user_id) WHERE user_id IS NOT NULL;
CREATE INDEX app_devices_last_seen_idx ON app_devices (last_seen_at);

-- The new permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'devices.view'),
    ('00000000-0000-7000-8000-000000000003', 'devices.view');
