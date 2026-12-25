CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
CREATE TABLE visits (id uuid, post_id uuid REFERENCES posts (id)) PARTITION BY HASH (id);
CREATE INDEX visits_post_id_idx ON ONLY visits (post_id);
CREATE TABLE visits_0 PARTITION OF visits FOR VALUES WITH (MODULUS 1, REMAINDER 0);
CREATE INDEX visits_0_post_id_idx ON visits_0 (post_id);
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX votes_post_id_idx ON votes (post_id);
