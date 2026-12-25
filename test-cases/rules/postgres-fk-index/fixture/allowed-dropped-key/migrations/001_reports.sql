CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE reports (
  id uuid PRIMARY KEY,
  post_id uuid,
  CONSTRAINT reports_post_fkey FOREIGN KEY (post_id) REFERENCES posts (id)
);
