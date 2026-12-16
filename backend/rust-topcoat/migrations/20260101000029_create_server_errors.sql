-- Server error log (docs/features/server-errors.md).

CREATE TABLE server_error_groups (
    id                UUID PRIMARY KEY,
    -- SHA-256 of the source, place, file and message; the same error has the same one.
    fingerprint       BYTEA       NOT NULL UNIQUE CHECK (octet_length(fingerprint) = 32),
    status            TEXT        NOT NULL CHECK (status IN ('open', 'resolved', 'ignored')),
    source            TEXT        NOT NULL CHECK (source IN ('request', 'job', 'server')),
    -- The route or the kind of job.
    place             TEXT,
    -- Of the latest report, like the next two.
    message           TEXT        NOT NULL,
    event             TEXT,
    location          TEXT        NOT NULL,
    panic             BOOLEAN     NOT NULL,
    total             BIGINT      NOT NULL,
    first_seen_at     TIMESTAMPTZ NOT NULL,
    last_seen_at      TIMESTAMPTZ NOT NULL,
    status_changed_at TIMESTAMPTZ,
    -- NULL after it opened again by itself.
    status_changed_by TEXT
);

CREATE INDEX server_error_groups_seen_idx ON server_error_groups (last_seen_at DESC, id DESC);
CREATE INDEX server_error_groups_status_idx
    ON server_error_groups (status, last_seen_at DESC, id DESC);

-- How often, per hour. One row however often it happens.
CREATE TABLE server_error_counts (
    group_id UUID        NOT NULL REFERENCES server_error_groups (id) ON DELETE CASCADE,
    hour     TIMESTAMPTZ NOT NULL,
    count    BIGINT      NOT NULL,
    PRIMARY KEY (group_id, hour)
);

CREATE INDEX server_error_counts_hour_idx ON server_error_counts (hour);

-- The newest reports of each group.
CREATE TABLE server_error_samples (
    id          UUID PRIMARY KEY,
    group_id    UUID        NOT NULL REFERENCES server_error_groups (id) ON DELETE CASCADE,
    occurred_at TIMESTAMPTZ NOT NULL,
    request_id  UUID,
    message     TEXT        NOT NULL,
    location    TEXT        NOT NULL,
    context     TEXT,
    backtrace   TEXT
);

CREATE INDEX server_error_samples_group_idx
    ON server_error_samples (group_id, occurred_at DESC, id DESC);
CREATE INDEX server_error_samples_request_idx
    ON server_error_samples (request_id) WHERE request_id IS NOT NULL;

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'server_errors.view'),
    ('00000000-0000-7000-8000-000000000002', 'server_errors.manage'),
    ('00000000-0000-7000-8000-000000000003', 'server_errors.view');
