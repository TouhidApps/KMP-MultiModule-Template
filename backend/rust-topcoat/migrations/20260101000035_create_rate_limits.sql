-- API calls per hour and who makes them (docs/features/rate-limits.md). The
-- limits themselves are counted in the memory of each server.

CREATE TABLE api_call_counts (
    hour    TIMESTAMPTZ PRIMARY KEY,
    calls   BIGINT NOT NULL,
    blocked BIGINT NOT NULL
);

-- Only callers that were busy or refused in that hour.
CREATE TABLE api_callers (
    hour    TIMESTAMPTZ NOT NULL,
    -- `CallerKind` in the code: address, install, user.
    kind    TEXT        NOT NULL,
    -- An IP address (or IPv6 /64 network) or a UUID. No foreign key: an
    -- install need not be registered.
    caller  TEXT        NOT NULL,
    calls   BIGINT      NOT NULL,
    blocked BIGINT      NOT NULL,
    PRIMARY KEY (hour, kind, caller)
);

CREATE INDEX api_callers_kind_idx ON api_callers (kind, hour);
CREATE INDEX api_callers_caller_idx ON api_callers (kind, caller);

-- Refused calls: one row per hour, caller and route.
CREATE TABLE blocked_api_calls (
    id      UUID PRIMARY KEY,
    hour    TIMESTAMPTZ NOT NULL,
    kind    TEXT        NOT NULL,
    caller  TEXT        NOT NULL,
    route   TEXT        NOT NULL,
    times   BIGINT      NOT NULL,
    last_at TIMESTAMPTZ NOT NULL,
    UNIQUE (hour, kind, caller, route)
);

CREATE INDEX blocked_api_calls_last_idx ON blocked_api_calls (last_at DESC, id DESC);
CREATE INDEX blocked_api_calls_caller_idx ON blocked_api_calls (kind, caller);

-- The new permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'rate_limits.view'),
    ('00000000-0000-7000-8000-000000000003', 'rate_limits.view');
