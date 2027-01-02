CREATE TABLE posts (
  id int PRIMARY KEY,
  body text,
  slug text GENERATED ALWAYS AS (lower(body)) STORED
);
