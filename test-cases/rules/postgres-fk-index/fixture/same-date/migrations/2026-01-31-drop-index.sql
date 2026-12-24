DROP INDEX comments_post_id_idx;
DROP INDEX pins_post_id_idx;
CREATE INDEX pins_post_id_id_idx ON pins (post_id, id);
