-- Copies of the database (docs/features/backups.md). The copies themselves are
-- in the file storage.

CREATE TABLE backups (
    id          UUID PRIMARY KEY,
    storage_key TEXT        NOT NULL UNIQUE,
    status      TEXT        NOT NULL CHECK (status IN ('running', 'done', 'failed')),
    started_at  TIMESTAMPTZ NOT NULL,
    finished_at TIMESTAMPTZ,
    size_bytes  BIGINT,
    -- Why it failed.
    reason      TEXT,
    CHECK ((status = 'running') = (finished_at IS NULL)),
    CHECK ((status = 'done') = (size_bytes IS NOT NULL)),
    CHECK ((status = 'failed') = (reason IS NOT NULL))
);

CREATE INDEX backups_started_idx ON backups (started_at DESC, id DESC);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'backups.view'),
    ('00000000-0000-7000-8000-000000000002', 'backups.manage'),
    ('00000000-0000-7000-8000-000000000003', 'backups.view');
