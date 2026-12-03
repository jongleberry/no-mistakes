CREATE TABLE generated_storage (
  input integer,
  explicit_virtual integer GENERATED ALWAYS AS (input + 1) VIRTUAL,
  default_virtual integer GENERATED ALWAYS AS (input + 2),
  explicit_stored integer GENERATED ALWAYS AS (input + 3) STORED
);

ALTER TABLE generated_storage
  ADD COLUMN added_default integer GENERATED ALWAYS AS (input + 4);
