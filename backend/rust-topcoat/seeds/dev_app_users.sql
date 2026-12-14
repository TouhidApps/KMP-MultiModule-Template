-- Demo app users for local development and UAT only. Never run in PROD.
--   psql "$DATABASE_URL" -f seeds/dev_app_users.sql

INSERT INTO app_users (id, email, name, status, created_at)
SELECT
    gen_random_uuid(),
    'user' || n || '@example.com',
    CASE WHEN n % 3 = 0 THEN NULL ELSE 'Demo User ' || n END,
    CASE WHEN n % 7 = 0 THEN 'suspended' ELSE 'active' END,
    now() - (n || ' hours')::interval
FROM generate_series(1, 120) AS n
ON CONFLICT (email) DO NOTHING;
