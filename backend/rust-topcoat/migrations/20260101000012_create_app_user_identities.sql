-- Google and Apple accounts linked to app users (docs/features/app-auth.md).

CREATE TABLE app_user_identities (
    provider   TEXT        NOT NULL CHECK (provider IN ('google', 'apple')),
    -- The provider's stable user id (`sub` in its ID token).
    subject    TEXT        NOT NULL,
    user_id    UUID        NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (provider, subject)
);

CREATE INDEX app_user_identities_user_idx ON app_user_identities (user_id);
