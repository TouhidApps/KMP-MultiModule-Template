-- The app's notification list (docs/features/push.md#inbox): the pushes that
-- reached a user or an install, and when each was read.

ALTER TABLE push_recipients
    -- Who was signed in on the device when the push was sent. The device may
    -- change hands later; its old messages must not.
    ADD COLUMN user_id UUID REFERENCES app_users (id) ON DELETE SET NULL,
    -- Read in the list, or tapped. Not an open: the stats don't count it.
    ADD COLUMN read_at TIMESTAMPTZ;

-- Pushes already sent: a push for one user is theirs; for the others the
-- device's user now is the best guess.
UPDATE push_recipients r
SET user_id = CASE WHEN p.user_email IS NOT NULL THEN p.user_id ELSE d.user_id END,
    read_at = r.opened_at
FROM pushes p, app_devices d
WHERE p.id = r.push_id AND d.id = r.device_id;

-- A user's and an install's lists.
CREATE INDEX push_recipients_by_user ON push_recipients (user_id, tried_at DESC) WHERE status = 'sent';
CREATE INDEX push_recipients_by_device ON push_recipients (device_id, tried_at DESC) WHERE status = 'sent';
