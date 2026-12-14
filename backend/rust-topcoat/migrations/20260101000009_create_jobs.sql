-- Background jobs and schedules (docs/features/jobs.md).

CREATE TABLE jobs (
    id           UUID PRIMARY KEY,
    kind         TEXT        NOT NULL CHECK (kind ~ '^[a-z_]+\.[a-z_]+$'),
    payload      JSONB       NOT NULL DEFAULT 'null'::jsonb,
    status       TEXT        NOT NULL
                 CHECK (status IN ('queued', 'running', 'succeeded', 'dead', 'cancelled')),
    attempts     INTEGER     NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts INTEGER     NOT NULL CHECK (max_attempts >= 1),
    run_at       TIMESTAMPTZ NOT NULL,
    locked_until TIMESTAMPTZ,
    last_error   TEXT,
    unique_key   TEXT,
    created_at   TIMESTAMPTZ NOT NULL,
    finished_at  TIMESTAMPTZ
);

-- What workers poll: due queued jobs, and running jobs whose lease ran out.
CREATE INDEX jobs_due_idx ON jobs (run_at) WHERE status = 'queued';
CREATE INDEX jobs_leased_idx ON jobs (locked_until) WHERE status = 'running';
-- The admin list, newest first, optionally by status.
CREATE INDEX jobs_created_idx ON jobs (created_at DESC, id DESC);
CREATE INDEX jobs_status_created_idx ON jobs (status, created_at DESC, id DESC);
-- One waiting or running job per unique key.
CREATE UNIQUE INDEX jobs_unique_key_idx ON jobs (unique_key)
    WHERE unique_key IS NOT NULL AND status IN ('queued', 'running');

CREATE TABLE job_schedules (
    kind        TEXT PRIMARY KEY,
    enabled     BOOLEAN     NOT NULL DEFAULT TRUE,
    next_run_at TIMESTAMPTZ NOT NULL,
    last_run_at TIMESTAMPTZ
);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'jobs.view'),
    ('00000000-0000-7000-8000-000000000002', 'jobs.manage'),
    ('00000000-0000-7000-8000-000000000003', 'jobs.view');
