-- Outgoing call log (docs/features/outgoing-calls.md).

-- How often and how fast, per hour. One row however many calls.
CREATE TABLE outgoing_call_counts (
    hour       TIMESTAMPTZ NOT NULL,
    -- `Operation` in the code; it also says which service.
    operation  TEXT        NOT NULL,
    calls      BIGINT      NOT NULL,
    failures   BIGINT      NOT NULL,
    total_ms   BIGINT      NOT NULL,
    slowest_ms BIGINT      NOT NULL,
    PRIMARY KEY (hour, operation)
);

-- Single calls, without the successful ones of frequent operations.
CREATE TABLE outgoing_calls (
    id          UUID PRIMARY KEY,
    operation   TEXT        NOT NULL,
    started_at  TIMESTAMPTZ NOT NULL,
    duration_ms BIGINT      NOT NULL,
    -- The HTTP status or SMTP code, when there was an answer.
    status      INTEGER,
    -- NULL: it worked.
    error       TEXT,
    -- The route or the kind of job.
    place       TEXT,
    request_id  UUID
);

CREATE INDEX outgoing_calls_started_idx ON outgoing_calls (started_at DESC, id DESC);
CREATE INDEX outgoing_calls_failed_idx
    ON outgoing_calls (started_at DESC, id DESC) WHERE error IS NOT NULL;
CREATE INDEX outgoing_calls_request_idx
    ON outgoing_calls (request_id) WHERE request_id IS NOT NULL;

-- The new permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'outgoing_calls.view'),
    ('00000000-0000-7000-8000-000000000003', 'outgoing_calls.view');
