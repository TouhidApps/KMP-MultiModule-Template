-- Push templates (docs/features/push.md#templates): a named message that
-- admins start a push from. The audience and send time belong to each push.
-- Managed with the push permissions (push.view, push.send): no new grants.

CREATE TABLE push_templates (
    id           UUID PRIMARY KEY,
    name         TEXT        NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    -- Translated, as in pushes: {"en": "...", "bn": "..."}.
    title        JSONB       NOT NULL CHECK (jsonb_typeof(title) = 'object'),
    body         JSONB       NOT NULL CHECK (jsonb_typeof(body) = 'object'),
    image_url    TEXT        CHECK (image_url ~ '^(https://|/files/public/)\S+$' AND char_length(image_url) <= 500),
    action       TEXT        NOT NULL CHECK (action IN ('default', 'deeplink', 'app_update', 'web_url')),
    target       TEXT        CHECK ((action = 'deeplink') = (target IS NOT NULL)),
    target_param TEXT        CHECK (char_length(target_param) <= 100),
    url          TEXT        CHECK ((action = 'web_url') = (url IS NOT NULL)
                                    AND (url IS NULL OR (url ~ '^https://\S+$' AND char_length(url) <= 500))),
    -- Pushes started from it.
    use_count    INTEGER     NOT NULL DEFAULT 0 CHECK (use_count >= 0),
    last_used_at TIMESTAMPTZ,
    revision     INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at   TIMESTAMPTZ NOT NULL,
    created_by   UUID        REFERENCES admins (id) ON DELETE SET NULL,
    updated_at   TIMESTAMPTZ NOT NULL,
    updated_by   UUID        REFERENCES admins (id) ON DELETE SET NULL
);

-- One name per template, case ignored; also the list's order.
CREATE UNIQUE INDEX push_templates_name ON push_templates (lower(name));
