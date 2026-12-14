-- Roles and permissions for admins (docs/features/roles-and-permissions.md).
--
-- Permissions are declared in code by each feature (`<feature>.<action>`).
-- A role is a named set of them. Three roles are built in, with fixed ids that
-- the code also uses (`BuiltinRole::id`):
--   owner  every permission, including later ones (none are stored)
--   admin  every permission that exists today
--   viewer every `*.view` permission
-- A feature that adds a permission later grants it to `admin` (and `viewer`
-- for `*.view`) in its own migration.

CREATE TABLE admin_roles (
    id          UUID PRIMARY KEY,
    builtin     TEXT UNIQUE CHECK (builtin IN ('owner', 'admin', 'viewer')),
    name        TEXT        NOT NULL CHECK (length(name) BETWEEN 1 AND 50),
    description TEXT        NOT NULL DEFAULT '' CHECK (length(description) <= 200),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX admin_roles_name_idx ON admin_roles (lower(name));

CREATE TABLE admin_role_permissions (
    role_id    UUID NOT NULL REFERENCES admin_roles (id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission ~ '^[a-z_]+\.[a-z_]+$'),
    PRIMARY KEY (role_id, permission)
);

INSERT INTO admin_roles (id, builtin, name, description) VALUES
    ('00000000-0000-7000-8000-000000000001', 'owner', 'Owner',
     'Full access, including features added later. Only owners can change other owners.'),
    ('00000000-0000-7000-8000-000000000002', 'admin', 'Admin',
     'Can change everything except other owners.'),
    ('00000000-0000-7000-8000-000000000003', 'viewer', 'Viewer',
     'Can look at everything but change nothing.');

INSERT INTO admin_role_permissions (role_id, permission)
SELECT '00000000-0000-7000-8000-000000000002', permission
FROM unnest(ARRAY[
    'users.view', 'users.manage',
    'app_status.view', 'app_status.manage',
    'audit.view',
    'admins.view', 'admins.manage',
    'roles.manage'
]) AS permission;

INSERT INTO admin_role_permissions (role_id, permission)
SELECT '00000000-0000-7000-8000-000000000003', permission
FROM unnest(ARRAY['users.view', 'app_status.view', 'audit.view', 'admins.view']) AS permission;

-- Existing admins keep what they could do. The oldest active admin becomes
-- the owner, so every installation has one.
ALTER TABLE admins ADD COLUMN role_id UUID REFERENCES admin_roles (id) ON DELETE RESTRICT;

UPDATE admins
SET role_id = CASE role
    WHEN 'admin' THEN '00000000-0000-7000-8000-000000000002'::uuid
    ELSE '00000000-0000-7000-8000-000000000003'::uuid
END;

UPDATE admins
SET role_id = '00000000-0000-7000-8000-000000000001'
WHERE id = (
    SELECT id FROM admins
    WHERE status = 'active' AND role = 'admin'
    ORDER BY created_at, id
    LIMIT 1
);

ALTER TABLE admins ALTER COLUMN role_id SET NOT NULL;
ALTER TABLE admins DROP COLUMN role;

CREATE INDEX admins_role_id_idx ON admins (role_id);
