-- Feature switches (docs/features/feature-switches.md).
--
-- Switches are declared in code with a default. Only switches an admin
-- changed have a row; the rule says who gets the feature.

CREATE TABLE feature_switches (
    key             TEXT PRIMARY KEY CHECK (key ~ '^[a-z_]+\.[a-z_]+$'),
    enabled         BOOLEAN     NOT NULL,
    -- Only these platforms; empty means every platform.
    platforms       TEXT[]      NOT NULL DEFAULT '{}'
                    CHECK (platforms <@ ARRAY['android', 'ios', 'desktop', 'web']),
    -- Builds below this never get the feature; NULL means no limit.
    min_build       INTEGER     CHECK (min_build > 0),
    -- Share of installs, picked by install id.
    rollout_percent SMALLINT    NOT NULL DEFAULT 100 CHECK (rollout_percent BETWEEN 0 AND 100),
    updated_by      UUID        REFERENCES admins (id) ON DELETE SET NULL,
    updated_at      TIMESTAMPTZ NOT NULL
);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'features.view'),
    ('00000000-0000-7000-8000-000000000002', 'features.manage'),
    ('00000000-0000-7000-8000-000000000003', 'features.view');
