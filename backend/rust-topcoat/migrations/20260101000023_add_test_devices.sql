-- Test devices (docs/features/devices.md, docs/features/push.md): phones that
-- get test sends of pushes. A device is a test device when the app says it
-- is a UAT or debug build, or when an admin marked it (a QA phone running a
-- release build). Test devices still get normal pushes.

ALTER TABLE app_devices
    -- Sent by the app at every check-in (`testBuild`).
    ADD COLUMN test_build  BOOLEAN NOT NULL DEFAULT false,
    -- Set by an admin; kept across check-ins.
    ADD COLUMN test_marked BOOLEAN NOT NULL DEFAULT false;

CREATE INDEX app_devices_test ON app_devices (platform, last_seen_at DESC)
    WHERE (test_build OR test_marked) AND push_token IS NOT NULL;

-- Marking test devices is for Admins (the Owner has every permission).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'devices.manage');
