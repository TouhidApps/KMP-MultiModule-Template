-- System health (docs/features/system-health.md) stores nothing. The new
-- permission for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'system_health.view'),
    ('00000000-0000-7000-8000-000000000003', 'system_health.view');
