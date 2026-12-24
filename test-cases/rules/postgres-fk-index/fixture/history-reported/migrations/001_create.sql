CREATE TABLE posts (id uuid PRIMARY KEY, slug text UNIQUE);
CREATE TABLE comments (
  id uuid PRIMARY KEY,
  post_id uuid NOT NULL REFERENCES posts (id) ON DELETE CASCADE
);
CREATE INDEX comments_post_id_idx ON comments (post_id);
CREATE TABLE votes (id uuid PRIMARY KEY, post_id uuid CONSTRAINT votes_post_key UNIQUE REFERENCES posts (id));
CREATE TABLE reads (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX reads_post_id_idx ON reads (post_id);
CREATE TABLE shares (id uuid PRIMARY KEY, article_id uuid REFERENCES posts (id));
CREATE TABLE pins (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX pins_post_id_idx ON pins (post_id);
CREATE TABLE views (id uuid PRIMARY KEY);
ALTER TABLE views
  ADD COLUMN post_id uuid REFERENCES posts (id);
CREATE INDEX views_post_id_idx ON views (post_id);
CREATE TABLE replies (
  id uuid PRIMARY KEY,
  post_id uuid NOT NULL,
  reader_id uuid
    REFERENCES posts (id),
  FOREIGN KEY (post_id) REFERENCES posts (id)
);
CREATE INDEX replies_post_id_idx ON replies (post_id);
CREATE INDEX replies_reader_id_idx ON replies (reader_id);
CREATE TABLE marks (id uuid PRIMARY KEY, post_id uuid, reader_id uuid);
ALTER TABLE marks
  ADD CONSTRAINT marks_post_fkey
  FOREIGN KEY (post_id) REFERENCES posts (id),
  ADD CONSTRAINT marks_reader_fkey
  FOREIGN KEY (reader_id) REFERENCES posts (id);
CREATE INDEX marks_post_id_idx ON marks (post_id);
