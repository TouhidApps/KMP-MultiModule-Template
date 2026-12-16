-- App error monitor (docs/features/app-errors.md). Nothing here is linked to
-- a user or an install.

CREATE TABLE app_error_groups (
    id                UUID PRIMARY KEY,
    -- SHA-256 of the class, tag and place; the same error has the same one.
    fingerprint       BYTEA       NOT NULL UNIQUE CHECK (octet_length(fingerprint) = 32),
    status            TEXT        NOT NULL CHECK (status IN ('open', 'resolved', 'ignored')),
    exception_class   TEXT,
    tag               TEXT,
    -- Of the latest report.
    message           TEXT        NOT NULL,
    fatal             BOOLEAN     NOT NULL,
    total             BIGINT      NOT NULL,
    first_seen_at     TIMESTAMPTZ NOT NULL,
    last_seen_at      TIMESTAMPTZ NOT NULL,
    status_changed_at TIMESTAMPTZ,
    -- NULL after it opened again by itself.
    status_changed_by TEXT,
    alerted_at        TIMESTAMPTZ
);

CREATE INDEX app_error_groups_seen_idx ON app_error_groups (last_seen_at DESC, id DESC);
CREATE INDEX app_error_groups_status_idx
    ON app_error_groups (status, last_seen_at DESC, id DESC);

-- How often, per hour. One row however many reports arrive.
CREATE TABLE app_error_counts (
    group_id    UUID        NOT NULL REFERENCES app_error_groups (id) ON DELETE CASCADE,
    hour        TIMESTAMPTZ NOT NULL,
    platform    TEXT        NOT NULL CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    app_version TEXT        NOT NULL,
    count       BIGINT      NOT NULL,
    PRIMARY KEY (group_id, hour, platform, app_version)
);

CREATE INDEX app_error_counts_hour_idx ON app_error_counts (hour);

-- The newest reports of each group, with their stack traces.
CREATE TABLE app_error_samples (
    id          UUID PRIMARY KEY,
    group_id    UUID        NOT NULL REFERENCES app_error_groups (id) ON DELETE CASCADE,
    received_at TIMESTAMPTZ NOT NULL,
    occurred_at TIMESTAMPTZ NOT NULL,
    platform    TEXT        NOT NULL CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    app_version TEXT        NOT NULL,
    build       INTEGER     CHECK (build >= 0),
    os_version  TEXT,
    model       TEXT,
    screen      TEXT,
    fatal       BOOLEAN     NOT NULL,
    message     TEXT        NOT NULL,
    stack_trace TEXT
);

CREATE INDEX app_error_samples_group_idx
    ON app_error_samples (group_id, received_at DESC, id DESC);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'app_errors.view'),
    ('00000000-0000-7000-8000-000000000002', 'app_errors.manage'),
    ('00000000-0000-7000-8000-000000000003', 'app_errors.view');
