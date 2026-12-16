-- Web analytics (docs/features/web-analytics.md). Counts only: nothing here
-- is about one visitor.

CREATE TABLE web_counts (
    -- UTC.
    day   DATE   NOT NULL,
    -- What the name is: a path, a traffic source, a campaign, a store.
    kind  TEXT   NOT NULL
        CHECK (kind IN ('view', 'visit', 'source', 'campaign', 'store_click')),
    name  TEXT   NOT NULL,
    count BIGINT NOT NULL,
    PRIMARY KEY (kind, day, name)
);

-- For deleting old days.
CREATE INDEX web_counts_day_idx ON web_counts (day);

-- The new permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'web_analytics.view'),
    ('00000000-0000-7000-8000-000000000003', 'web_analytics.view');
