CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX votes_post_id_idx ON votes (post_id);
CREATE TABLE reads (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
