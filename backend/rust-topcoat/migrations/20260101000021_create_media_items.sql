-- The media library (docs/features/media.md): images uploaded once and
-- reused in pages, FAQs, notices, banners and pushes.
--
-- Each row names one public image in `files`; deleting the file deletes
-- the row. Content stores the image's path (`/files/public/…`), so it keeps
-- working when the site moves to another domain.

CREATE TABLE media_items (
    file_id    UUID PRIMARY KEY REFERENCES files (id) ON DELETE CASCADE,
    title      TEXT        NOT NULL CHECK (char_length(title) BETWEEN 1 AND 120),
    alt_text   TEXT        NOT NULL DEFAULT '' CHECK (char_length(alt_text) <= 250),
    revision   INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    updated_at TIMESTAMPTZ NOT NULL,
    updated_by UUID        REFERENCES admins (id) ON DELETE SET NULL
);

-- Notices may now show a library image as well as an https:// one.
ALTER TABLE notices
    DROP CONSTRAINT notices_image_url_check,
    ADD CONSTRAINT notices_image_url_check
        CHECK (image_url ~ '^(https://|/files/public/)\S+$' AND char_length(image_url) <= 500);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'media.view'),
    ('00000000-0000-7000-8000-000000000002', 'media.manage'),
    ('00000000-0000-7000-8000-000000000003', 'media.view');
