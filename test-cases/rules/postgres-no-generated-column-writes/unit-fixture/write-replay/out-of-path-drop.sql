SET search_path TO app;
DROP VIEW IF EXISTS v;
CREATE TABLE IF NOT EXISTS legacy.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE legacy.v SET g = 1;
