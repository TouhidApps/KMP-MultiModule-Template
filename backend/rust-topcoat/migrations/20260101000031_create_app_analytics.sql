-- App analytics (docs/features/app-analytics.md). Counts only: nothing here
-- links to a user, and an install is stored as a hash.

-- How often each thing happened, per UTC day and platform.
CREATE TABLE app_event_counts (
    day      DATE   NOT NULL,
    platform TEXT   NOT NULL CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    -- 'screen_view', 'ui_click' or a business event.
    name     TEXT   NOT NULL,
    -- Empty when the event has none.
    screen   TEXT   NOT NULL,
    element  TEXT   NOT NULL,
    count    BIGINT NOT NULL,
    PRIMARY KEY (day, platform, name, screen, element)
);

-- One row per install and day it was used, with what it ran last that day.
CREATE TABLE app_active_installs (
    day         DATE  NOT NULL,
    install     BYTEA NOT NULL CHECK (octet_length(install) = 32),
    platform    TEXT  NOT NULL CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    app_version TEXT  NOT NULL,
    PRIMARY KEY (day, install)
);

-- The new permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'app_analytics.view'),
    ('00000000-0000-7000-8000-000000000003', 'app_analytics.view');
