CREATE TABLE stage_scores (
  id integer PRIMARY KEY,
  raw_score integer NOT NULL,
  derived_key integer GENERATED ALWAYS AS (raw_score + 1) STORED UNIQUE
);

INSERT INTO stage_scores (id, raw_score)
VALUES (1, 10)
ON CONFLICT (derived_key) DO UPDATE SET raw_score = EXCLUDED.raw_score;

ALTER TABLE stage_scores DROP COLUMN derived_key;
