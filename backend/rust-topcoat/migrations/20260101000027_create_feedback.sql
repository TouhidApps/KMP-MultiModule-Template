-- Feedback from the app and the website (docs/features/feedback.md).

CREATE TABLE feedback (
    id                UUID PRIMARY KEY,
    source            TEXT        NOT NULL CHECK (source IN ('app', 'website')),
    category          TEXT        NOT NULL CHECK (category IN
                          ('bug', 'feature', 'question', 'complaint', 'praise', 'other')),
    status            TEXT        NOT NULL CHECK (status IN
                          ('new', 'in_progress', 'resolved', 'dismissed')),
    message           TEXT        NOT NULL CHECK (char_length(message) BETWEEN 5 AND 5000),
    reply_email       TEXT,
    -- Sent while signed in. With user_id gone, the account was deleted and
    -- the feedback.cleanup job deletes this row and its screenshot.
    from_account      BOOLEAN     NOT NULL,
    user_id           UUID        REFERENCES app_users (id) ON DELETE SET NULL,
    installation_id   UUID,
    platform          TEXT        CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    app_version       TEXT,
    build             INTEGER     CHECK (build >= 0),
    os_version        TEXT,
    model             TEXT,
    locale            TEXT,
    screenshot_id     UUID        REFERENCES files (id) ON DELETE SET NULL,
    created_at        TIMESTAMPTZ NOT NULL,
    status_changed_at TIMESTAMPTZ,
    status_changed_by TEXT
);

CREATE INDEX feedback_created_at_idx ON feedback (created_at DESC, id DESC);
CREATE INDEX feedback_status_idx ON feedback (status, created_at DESC, id DESC);
CREATE INDEX feedback_user_idx ON feedback (user_id) WHERE user_id IS NOT NULL;
CREATE INDEX feedback_orphans_idx ON feedback (id) WHERE from_account AND user_id IS NULL;
CREATE INDEX feedback_screenshot_idx ON feedback (screenshot_id) WHERE screenshot_id IS NOT NULL;

-- Private notes by admins; never sent to the app.
CREATE TABLE feedback_notes (
    id          UUID PRIMARY KEY,
    feedback_id UUID        NOT NULL REFERENCES feedback (id) ON DELETE CASCADE,
    author      TEXT        NOT NULL,
    body        TEXT        NOT NULL CHECK (char_length(body) BETWEEN 1 AND 2000),
    created_at  TIMESTAMPTZ NOT NULL
);

CREATE INDEX feedback_notes_feedback_idx ON feedback_notes (feedback_id, created_at, id);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'feedback.view'),
    ('00000000-0000-7000-8000-000000000002', 'feedback.manage'),
    ('00000000-0000-7000-8000-000000000003', 'feedback.view');
