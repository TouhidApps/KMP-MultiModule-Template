-- Append-only record of admin actions.

CREATE TABLE audit_logs (
    id             UUID PRIMARY KEY,
    actor_admin_id UUID        NOT NULL,
    actor_email    TEXT        NOT NULL,
    action         TEXT        NOT NULL,
    target         TEXT,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX audit_logs_created_at_id_idx ON audit_logs (created_at DESC, id DESC);
CREATE INDEX audit_logs_action_created_at_id_idx ON audit_logs (action, created_at DESC, id DESC);

-- Entries can be added but never changed or removed.
CREATE FUNCTION audit_logs_reject_change() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'audit_logs is append-only';
END;
$$;

CREATE TRIGGER audit_logs_append_only
    BEFORE UPDATE OR DELETE ON audit_logs
    FOR EACH ROW EXECUTE FUNCTION audit_logs_reject_change();
