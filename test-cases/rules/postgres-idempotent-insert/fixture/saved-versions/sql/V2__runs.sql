CREATE TABLE runs (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT runs_derived_key UNIQUE (derived)
);
