-- Pages (docs/features/pages.md): About, help and other content admins edit.
--
-- Title, description and body are translated: {"en": "...", "bn": "..."}.
-- The body is Markdown in the safe subset checked by the app. `revision`
-- goes up on every save, so two admins never overwrite each other.

CREATE TABLE pages (
    id          UUID PRIMARY KEY,
    slug        TEXT        NOT NULL UNIQUE
                CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND char_length(slug) <= 60),
    title       JSONB       NOT NULL CHECK (jsonb_typeof(title) = 'object'),
    description JSONB       NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(description) = 'object'),
    body        JSONB       NOT NULL CHECK (jsonb_typeof(body) = 'object'),
    published   BOOLEAN     NOT NULL DEFAULT FALSE,
    revision    INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at  TIMESTAMPTZ NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL,
    updated_by  UUID        REFERENCES admins (id) ON DELETE SET NULL
);

-- A starting About page. Template text: rewrite it for your app.
INSERT INTO pages (id, slug, title, description, body, published, created_at, updated_at)
VALUES (
    '00000000-0000-7000-8000-000000000101',
    'about',
    '{"en": "About us", "bn": "আমাদের কথা"}',
    '{"en": "Who makes the app, and how to reach us.", "bn": "অ্যাপটি কারা তৈরি করে এবং কীভাবে যোগাযোগ করবেন।"}',
    jsonb_build_object(
        'en', E'We build an app that works the same on Android, iOS, desktop and the web.\n\n## What we care about\n\n- **Speed:** it opens fast, even on a slow network.\n- **Privacy:** we only keep what the app needs. See the [privacy policy](/privacy).\n- **Your language:** use it in English or Bangla.\n\n## Contact\n\nQuestions or ideas? Write to us at [hello@example.com](mailto:hello@example.com).',
        'bn', E'আমরা এমন একটি অ্যাপ তৈরি করি যা অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ এবং ওয়েবে একইভাবে চলে।\n\n## আমাদের অগ্রাধিকার\n\n- **গতি:** ধীর নেটওয়ার্কেও দ্রুত খোলে।\n- **গোপনীয়তা:** অ্যাপের যা প্রয়োজন শুধু সেটুকুই রাখি। [গোপনীয়তা নীতি](/bn/privacy) দেখুন।\n- **আপনার ভাষা:** ইংরেজি বা বাংলায় ব্যবহার করুন।\n\n## যোগাযোগ\n\nপ্রশ্ন বা পরামর্শ? লিখুন [hello@example.com](mailto:hello@example.com) ঠিকানায়।'
    ),
    TRUE,
    now(),
    now()
);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'pages.view'),
    ('00000000-0000-7000-8000-000000000002', 'pages.manage'),
    ('00000000-0000-7000-8000-000000000003', 'pages.view');
