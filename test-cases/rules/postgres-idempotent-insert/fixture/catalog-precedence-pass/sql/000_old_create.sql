-- Historical initial CREATE TABLE before a later migration dropped the GENERATED expression.
CREATE TABLE widgets (
  id integer PRIMARY KEY,
  raw_code integer NOT NULL,
  derived_key integer GENERATED ALWAYS AS (raw_code + 1) STORED
);
