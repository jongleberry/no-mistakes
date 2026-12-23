CREATE TABLE items (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED,
  CONSTRAINT items_derived_key UNIQUE (derived)
);
