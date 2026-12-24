-- +goose Up
DROP INDEX comments_post_id_idx;

-- +goose Down
CREATE INDEX comments_post_id_idx ON comments (post_id);
