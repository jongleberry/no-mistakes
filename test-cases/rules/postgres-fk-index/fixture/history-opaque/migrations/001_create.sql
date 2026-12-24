CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id), reader_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
CREATE INDEX comments_reader_id_idx ON comments (reader_id);
