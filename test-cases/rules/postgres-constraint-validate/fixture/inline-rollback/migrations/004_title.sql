-- +migrate Up
ALTER TABLE comments DROP CONSTRAINT comments_title_check;
ALTER TABLE comments ADD CONSTRAINT comments_title_check CHECK (length(title) > 2) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_title_check;

-- +migrate Down
-- The old constraint comes back, but only in a rollback.
ALTER TABLE comments DROP CONSTRAINT comments_title_check;
ALTER TABLE comments ADD CONSTRAINT comments_title_check CHECK (title <> '') NOT VALID;
