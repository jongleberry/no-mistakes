CREATE TABLE derived_columns AS SELECT 42 AS hidden;
CREATE UNIQUE INDEX derived_idx ON derived_columns (hidden);
ALTER TABLE derived_columns ADD CONSTRAINT derived_key UNIQUE USING INDEX derived_idx;
ALTER TABLE derived_columns DROP COLUMN IF EXISTS hidden;

CREATE TABLE proven_columns (id integer PRIMARY KEY);
ALTER TABLE proven_columns DROP COLUMN IF EXISTS absent;
