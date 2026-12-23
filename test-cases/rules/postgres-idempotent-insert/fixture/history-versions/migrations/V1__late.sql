CREATE TABLE late (
  id int,
  a int,
  derived int GENERATED ALWAYS AS (a + 1) STORED
);
