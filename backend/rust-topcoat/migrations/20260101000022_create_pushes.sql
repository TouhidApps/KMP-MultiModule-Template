-- Push notifications (docs/features/push.md): campaigns written in the admin,
-- sent through FCM by the `push.send` job, with a row per device that got
-- one for the stats.

CREATE TABLE pushes (
    id                   UUID PRIMARY KEY,
    -- Translated: {"en": "...", "bn": "..."}.
    title                JSONB       NOT NULL CHECK (jsonb_typeof(title) = 'object'),
    body                 JSONB       NOT NULL CHECK (jsonb_typeof(body) = 'object'),
    image_url            TEXT        CHECK (image_url ~ '^(https://|/files/public/)\S+$' AND char_length(image_url) <= 500),
    -- What a tap opens: the app's list, an app page, the store, a web page.
    action               TEXT        NOT NULL CHECK (action IN ('default', 'deeplink', 'app_update', 'web_url')),
    target               TEXT        CHECK ((action = 'deeplink') = (target IS NOT NULL)),
    target_param         TEXT        CHECK (char_length(target_param) <= 100),
    url                  TEXT        CHECK ((action = 'web_url') = (url IS NOT NULL)
                                            AND (url IS NULL OR (url ~ '^https://\S+$' AND char_length(url) <= 500))),
    -- The audience; empty arrays mean every platform or language.
    platforms            TEXT[]      NOT NULL DEFAULT '{}' CHECK (platforms <@ ARRAY['android', 'ios']),
    locales              TEXT[]      NOT NULL DEFAULT '{}',
    -- One user's devices. The email stays when the user is deleted, so the
    -- push then reaches nobody instead of everyone.
    user_id              UUID        REFERENCES app_users (id) ON DELETE SET NULL,
    user_email           TEXT,
    signed_in_only       BOOLEAN     NOT NULL DEFAULT false,
    status               TEXT        NOT NULL CHECK (status IN ('draft', 'scheduled', 'sending', 'sent', 'stopped')),
    scheduled_at         TIMESTAMPTZ,
    sent_at              TIMESTAMPTZ,
    finished_at          TIMESTAMPTZ,
    last_error           TEXT,
    -- Set when the recipients were chosen, so they are chosen once.
    recipients_chosen_at TIMESTAMPTZ,
    revision             INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at           TIMESTAMPTZ NOT NULL,
    created_by           UUID        REFERENCES admins (id) ON DELETE SET NULL,
    updated_at           TIMESTAMPTZ NOT NULL,
    updated_by           UUID        REFERENCES admins (id) ON DELETE SET NULL,
    CHECK (status <> 'scheduled' OR scheduled_at IS NOT NULL)
);

CREATE INDEX pushes_newest ON pushes (created_at DESC, id DESC);
CREATE INDEX pushes_by_status ON pushes (status, created_at DESC, id DESC);

-- One row per device a push went to. The token is kept only until the
-- device was tried; platform and locale stay for the stats.
CREATE TABLE push_recipients (
    id          UUID PRIMARY KEY,
    push_id     UUID        NOT NULL REFERENCES pushes (id) ON DELETE CASCADE,
    device_id   UUID        REFERENCES app_devices (id) ON DELETE SET NULL,
    platform    TEXT        NOT NULL,
    locale      TEXT,
    token       TEXT,
    status      TEXT        NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed')),
    error       TEXT,
    tried_at    TIMESTAMPTZ,
    received_at TIMESTAMPTZ,
    opened_at   TIMESTAMPTZ,
    UNIQUE (push_id, device_id)
);

CREATE INDEX push_recipients_pending ON push_recipients (push_id, id) WHERE status = 'pending';

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'push.view'),
    ('00000000-0000-7000-8000-000000000002', 'push.send'),
    ('00000000-0000-7000-8000-000000000003', 'push.view');
