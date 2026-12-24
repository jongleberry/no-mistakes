ALTER TABLE comments RENAME COLUMN post_id TO article_id;
CREATE INDEX comments_article_id_idx ON comments (article_id);
ALTER TABLE votes RENAME COLUMN post_id TO article_id;
CREATE INDEX votes_article_id_idx ON votes (article_id);
