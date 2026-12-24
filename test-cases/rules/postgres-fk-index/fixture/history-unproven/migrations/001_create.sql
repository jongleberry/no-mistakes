CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
-- Another migration set creates accounts, so its foreign key is judged from this file alone.
ALTER TABLE accounts ADD CONSTRAINT accounts_post_fkey FOREIGN KEY (post_id) REFERENCES posts (id);
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id), comment_id uuid REFERENCES comments (id));
CREATE INDEX votes_post_id_idx ON votes (post_id);
CREATE INDEX votes_comment_id_idx ON votes (comment_id);
CREATE TABLE pins (id uuid PRIMARY KEY, post_id uuid CONSTRAINT pins_post_key UNIQUE REFERENCES posts (id));
CREATE TABLE reads (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX reads_post_id_idx ON reads (post_id);
CREATE INDEX reads_post_id_id_idx ON reads (post_id, id);
CREATE TABLE holds (id uuid PRIMARY KEY REFERENCES posts (id), state text, reader_id uuid, writer_id uuid);
CREATE INDEX holds_reader_id_idx ON holds (reader_id);
CREATE INDEX holds_writer_id_idx ON holds (writer_id);
ALTER TABLE holds ADD CONSTRAINT holds_reader_fkey FOREIGN KEY (reader_id) REFERENCES posts (id);
ALTER TABLE holds ADD CONSTRAINT holds_writer_fkey FOREIGN KEY (writer_id) REFERENCES posts (id);
