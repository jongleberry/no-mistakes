CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
CREATE INDEX comments_post_id_new ON comments (post_id);
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX votes_post_id_idx ON votes (post_id);
CREATE INDEX votes_post_id_new ON votes (post_id);
CREATE TABLE likes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX likes_post_id_idx ON likes (post_id);
