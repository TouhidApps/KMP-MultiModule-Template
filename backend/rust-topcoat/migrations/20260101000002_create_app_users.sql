-- End users of the KMP app, managed from the admin panel.

CREATE TABLE app_users (
    id         UUID PRIMARY KEY,
    email      TEXT        NOT NULL UNIQUE CHECK (email = lower(email)),
    name       TEXT,
    status     TEXT        NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'suspended')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Keyset pagination: ORDER BY created_at DESC, id DESC.
CREATE INDEX app_users_created_at_id_idx ON app_users (created_at DESC, id DESC);
CREATE INDEX app_users_status_created_at_id_idx ON app_users (status, created_at DESC, id DESC);
