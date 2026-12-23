CREATE TABLE jobs (
  id int,
  a int,
  b int,
  derived int GENERATED ALWAYS AS (a + b) STORED UNIQUE
);
