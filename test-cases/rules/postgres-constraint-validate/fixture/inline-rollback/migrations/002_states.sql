-- +goose Up
ALTER TABLE comments DROP CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open', 'closed')) NOT VALID;

-- +goose Down
ALTER TABLE comments DROP CONSTRAINT comments_state_check;
ALTER TABLE comments ADD CONSTRAINT comments_state_check CHECK (state IN ('open')) NOT VALID;
ALTER TABLE comments VALIDATE CONSTRAINT comments_state_check;
