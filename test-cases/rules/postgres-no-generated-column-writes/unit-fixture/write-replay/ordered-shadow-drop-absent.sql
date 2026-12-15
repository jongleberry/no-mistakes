BEGIN;
CREATE TEMP TABLE items (id int) ON COMMIT DROP;
SET search_path TO public, pg_temp;
DROP TABLE items;
CREATE TEMP TABLE IF NOT EXISTS items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
COMMIT;
UPDATE pg_temp.items SET g = 1;
