-- The profile photo an app user uploads (docs/features/app-profile.md). The
-- file is public (its URL is unguessable) and deleted when replaced or when
-- the account is deleted; SET NULL only covers a file removed another way.
ALTER TABLE app_users
    ADD COLUMN photo_file_id UUID REFERENCES files (id) ON DELETE SET NULL;
