CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
-- No selected file creates legacy, and its cascade cannot drop an index of comments.
DROP TABLE legacy CASCADE;
