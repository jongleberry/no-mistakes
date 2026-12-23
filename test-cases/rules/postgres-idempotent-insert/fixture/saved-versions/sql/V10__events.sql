CREATE TABLE events (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT events_derived_key UNIQUE (derived)
);
