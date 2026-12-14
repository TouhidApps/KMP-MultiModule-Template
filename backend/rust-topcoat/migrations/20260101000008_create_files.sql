-- Uploaded files (docs/features/files.md).
--
-- The bytes live in file storage (a folder or an S3 bucket) under `key`;
-- this table records what each object is and who uploaded it. Features keep
-- a `file_id` that references it.

CREATE TABLE files (
    id            UUID PRIMARY KEY,
    key           TEXT        NOT NULL UNIQUE,
    visibility    TEXT        NOT NULL CHECK (visibility IN ('public', 'private')),
    content_type  TEXT        NOT NULL,
    original_name TEXT        NOT NULL CHECK (char_length(original_name) BETWEEN 1 AND 200),
    size_bytes    BIGINT      NOT NULL CHECK (size_bytes > 0),
    width         INTEGER     CHECK (width > 0),
    height        INTEGER     CHECK (height > 0),
    sha256        TEXT        NOT NULL CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    -- At most one uploader; both empty means the system created it.
    admin_id      UUID        REFERENCES admins (id) ON DELETE SET NULL,
    user_id       UUID        REFERENCES app_users (id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL,
    CHECK (admin_id IS NULL OR user_id IS NULL)
);

CREATE INDEX files_created_at_idx ON files (created_at DESC, id DESC);
CREATE INDEX files_sha256_idx ON files (sha256);
