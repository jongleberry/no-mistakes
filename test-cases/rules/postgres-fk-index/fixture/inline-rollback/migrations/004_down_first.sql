-- +migrate Down
CREATE INDEX reads_post_id_idx ON reads (post_id);

-- +migrate Up
DROP INDEX reads_post_id_idx;
