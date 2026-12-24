-- Indexed under the new name.
ALTER TABLE comments RENAME COLUMN post_id TO article_id;
CREATE INDEX comments_article_id_idx ON comments (article_id);
-- The index goes, then the column gets a new name.
DROP INDEX votes_post_id_idx;
ALTER TABLE votes RENAME COLUMN post_id TO article_id;
-- Never indexed.
ALTER TABLE reads RENAME COLUMN post_id TO article_id;
-- One of two keys on the line of the check.
ALTER TABLE pins RENAME COLUMN post_id TO article_id;
CREATE INDEX pins_article_id_idx ON pins (article_id);
-- The check is dropped, the key stays.
ALTER TABLE likes DROP CONSTRAINT likes_post_check;
ALTER TABLE likes RENAME COLUMN post_id TO article_id;
CREATE INDEX likes_article_id_idx ON likes (article_id);
