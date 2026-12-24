-- migrate:up
CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX votes_post_id_idx ON votes (post_id);
CREATE TABLE reads (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX reads_post_id_idx ON reads (post_id);
CREATE TABLE pins (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX pins_post_id_idx ON pins (post_id);

-- migrate:down
DROP INDEX pins_post_id_idx;
DROP TABLE pins;
DROP TABLE reads;
DROP TABLE votes;
DROP TABLE comments;
DROP TABLE posts;
