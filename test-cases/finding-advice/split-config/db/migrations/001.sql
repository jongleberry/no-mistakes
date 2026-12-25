CREATE TABLE posts (id uuid PRIMARY KEY);
CREATE TABLE comments (
  id uuid PRIMARY KEY,
  post_id uuid NOT NULL REFERENCES posts (id)
);
