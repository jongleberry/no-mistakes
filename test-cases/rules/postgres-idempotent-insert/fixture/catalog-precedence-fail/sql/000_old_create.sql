-- Historical initial CREATE TABLE before a later ALTER TABLE made derived_key GENERATED.
CREATE TABLE widgets (
  id integer PRIMARY KEY,
  raw_code integer NOT NULL,
  derived_key integer NOT NULL
);
