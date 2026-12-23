CREATE TABLE jobs (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT jobs_old UNIQUE (id)
);
