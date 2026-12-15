SET search_path TO "$user", app;
ALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;
SET search_path TO DEFAULT;
CREATE TEMP TABLE items (id integer);
UPDATE items SET g = 1;
