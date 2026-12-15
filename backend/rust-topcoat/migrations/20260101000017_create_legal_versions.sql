-- Privacy policy and Terms of service, versioned, with user consent
-- (docs/features/legal.md).
--
-- A published version is final: the trigger below refuses any change or
-- delete, so the text a user accepted can always be shown again.

CREATE TABLE legal_versions (
    id                  UUID PRIMARY KEY,
    doc_type            TEXT        NOT NULL CHECK (doc_type IN ('privacy', 'terms')),
    version             INTEGER     NOT NULL CHECK (version > 0),
    title               JSONB       NOT NULL CHECK (jsonb_typeof(title) = 'object'),
    body                JSONB       NOT NULL CHECK (jsonb_typeof(body) = 'object'),
    change_summary      JSONB       NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(change_summary) = 'object'),
    requires_acceptance BOOLEAN     NOT NULL DEFAULT FALSE,
    -- Both NULL while a draft.
    effective_at        TIMESTAMPTZ,
    published_at        TIMESTAMPTZ,
    published_by        UUID        REFERENCES admins (id) ON DELETE SET NULL,
    revision            INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at          TIMESTAMPTZ NOT NULL,
    updated_at          TIMESTAMPTZ NOT NULL,
    UNIQUE (doc_type, version),
    CHECK ((effective_at IS NULL) = (published_at IS NULL))
);

-- One draft per document.
CREATE UNIQUE INDEX legal_versions_one_draft ON legal_versions (doc_type) WHERE published_at IS NULL;
CREATE INDEX legal_versions_by_effect ON legal_versions (doc_type, effective_at DESC) WHERE published_at IS NOT NULL;

CREATE FUNCTION legal_versions_published_are_final() RETURNS trigger AS $$
BEGIN
    IF OLD.published_at IS NOT NULL THEN
        RAISE EXCEPTION 'legal version % v% is published and cannot change', OLD.doc_type, OLD.version;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER legal_versions_published_are_final
    BEFORE UPDATE OR DELETE ON legal_versions
    FOR EACH ROW EXECUTE FUNCTION legal_versions_published_are_final();

-- Who accepted which exact text, when and from where. Append-only; deleted
-- with the user's account.
CREATE TABLE legal_acceptances (
    id          UUID PRIMARY KEY,
    user_id     UUID        NOT NULL REFERENCES app_users (id) ON DELETE CASCADE,
    version_id  UUID        NOT NULL REFERENCES legal_versions (id),
    doc_type    TEXT        NOT NULL CHECK (doc_type IN ('privacy', 'terms')),
    version     INTEGER     NOT NULL,
    locale      TEXT        NOT NULL,
    body_sha256 TEXT        NOT NULL CHECK (body_sha256 ~ '^[0-9a-f]{64}$'),
    source      TEXT        NOT NULL CHECK (source IN ('signup', 'reaccept')),
    platform    TEXT        NOT NULL CHECK (platform IN ('android', 'ios', 'desktop', 'web')),
    app_build   INTEGER     CHECK (app_build >= 0),
    accepted_at TIMESTAMPTZ NOT NULL,
    UNIQUE (user_id, version_id)
);

CREATE INDEX legal_acceptances_by_user ON legal_acceptances (user_id, doc_type, version DESC);
CREATE INDEX legal_acceptances_by_version ON legal_acceptances (version_id);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'legal.view'),
    ('00000000-0000-7000-8000-000000000002', 'legal.edit'),
    ('00000000-0000-7000-8000-000000000002', 'legal.publish'),
    ('00000000-0000-7000-8000-000000000003', 'legal.view');
