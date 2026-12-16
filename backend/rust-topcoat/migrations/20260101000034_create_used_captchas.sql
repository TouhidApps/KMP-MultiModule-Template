-- Sums already answered on the sign-in and other public forms, so each works
-- once (docs/features/captcha.md). Rows are deleted when they expire.

CREATE TABLE used_captchas (
    id         UUID PRIMARY KEY,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX used_captchas_expires_at_idx ON used_captchas (expires_at);
