-- +goose Up
ALTER TABLE comments ADD COLUMN created_at timestamptz;
CREATE INDEX comments_post_created_idx ON comments (post_id, created_at);
-- +goose Down
ALTER TABLE comments DROP COLUMN created_at;
