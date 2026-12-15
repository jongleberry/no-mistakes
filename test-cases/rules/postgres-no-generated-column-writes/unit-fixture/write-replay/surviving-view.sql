SET search_path TO app, public;
CREATE VIEW v AS SELECT 1 AS id, 2 AS g;
DROP VIEW IF EXISTS public.v;
CREATE TABLE IF NOT EXISTS app.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE app.v SET g = 1;
