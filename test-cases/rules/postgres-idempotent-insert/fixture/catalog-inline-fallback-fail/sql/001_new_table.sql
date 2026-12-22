CREATE TABLE staged_items (
  id integer PRIMARY KEY,
  raw_code integer NOT NULL
);

ALTER TABLE staged_items
  ADD COLUMN derived_key integer GENERATED ALWAYS AS (raw_code + 1) STORED;

INSERT INTO staged_items (id, raw_code)
VALUES (1, 10)
ON CONFLICT (derived_key) DO UPDATE SET raw_code = EXCLUDED.raw_code;
