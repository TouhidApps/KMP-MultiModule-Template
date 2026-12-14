-- What the KMP app shows on start: update dialogs and maintenance.
-- Read by GET /api/v1/app/status.

CREATE TABLE release_policies (
    platform            TEXT PRIMARY KEY CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    latest_version      TEXT        NOT NULL,
    latest_build        INTEGER     NOT NULL CHECK (latest_build > 0),
    min_supported_build INTEGER     NOT NULL CHECK (min_supported_build >= 0),
    store_url           TEXT        NOT NULL CHECK (store_url LIKE 'https://%'),
    soft_update_enabled BOOLEAN     NOT NULL DEFAULT true,
    remind_after_hours  INTEGER     NOT NULL DEFAULT 24 CHECK (remind_after_hours >= 0),
    message             TEXT CHECK (char_length(message) <= 300),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (min_supported_build <= latest_build)
);

-- A single row (id = 1).
CREATE TABLE maintenance (
    id         SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    enabled    BOOLEAN NOT NULL DEFAULT false,
    message    TEXT CHECK (char_length(message) <= 300),
    started_at TIMESTAMPTZ
);

INSERT INTO maintenance (id) VALUES (1);
