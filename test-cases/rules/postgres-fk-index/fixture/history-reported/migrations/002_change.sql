-- The only index of comments.post_id goes away.
DROP INDEX comments_post_id_idx;
-- A unique constraint also was the index.
ALTER TABLE votes DROP CONSTRAINT votes_post_key;
-- The index has a new name when it is dropped.
ALTER INDEX reads_post_id_idx RENAME TO reads_by_post;
DROP INDEX IF EXISTS reads_by_post;
-- The renamed column never had an index.
ALTER TABLE shares RENAME COLUMN article_id TO post_id;
-- The replacement does not lead with the column.
DROP INDEX pins_post_id_idx;
CREATE INDEX pins_id_post_id_idx ON pins (id, post_id);
DROP INDEX public.views_post_id_idx;
-- Keys that start on a later line than their statement.
DROP INDEX replies_post_id_idx;
DROP INDEX replies_reader_id_idx;
DROP INDEX marks_post_id_idx;
