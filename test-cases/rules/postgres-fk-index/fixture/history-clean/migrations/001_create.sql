CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE drafts (
  id uuid PRIMARY KEY,
  post_id uuid REFERENCES posts (id) ON DELETE CASCADE
);
CREATE TABLE likes (
  id uuid PRIMARY KEY,
  post_id uuid REFERENCES posts (id) ON DELETE CASCADE
);
CREATE TABLE reports (
  id uuid PRIMARY KEY,
  post_id uuid,
  CONSTRAINT reports_post_fkey FOREIGN KEY (post_id) REFERENCES posts (id)
);
CREATE TABLE replies (id uuid PRIMARY KEY, article_id uuid REFERENCES posts (id));
CREATE TABLE marks (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE TABLE comments (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX comments_post_id_idx ON comments (post_id);
CREATE TABLE pins (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id));
CREATE INDEX pins_post_id_idx ON pins (post_id);
CREATE TABLE audits (id uuid PRIMARY KEY, post_id uuid REFERENCES posts (id)); -- fk-index-allow: posts are never deleted
CREATE INDEX audits_post_id_idx ON audits (post_id);
CREATE TABLE shares (id uuid PRIMARY KEY, post_id uuid, reader_id uuid);
ALTER TABLE shares
  ADD CONSTRAINT shares_post_fkey
  FOREIGN KEY (post_id) REFERENCES posts (id),
  ADD CONSTRAINT shares_reader_fkey
  FOREIGN KEY (reader_id) REFERENCES posts (id);
CREATE INDEX shares_reader_id_idx ON shares (reader_id);
