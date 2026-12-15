CREATE TABLE public.items (id integer);
SET search_path TO "$user", public;
ALTER TABLE items ADD COLUMN g integer GENERATED ALWAYS AS (id + 1) STORED;
RESET search_path;
BEGIN;
CREATE TEMP TABLE items (id integer, g integer) ON COMMIT DROP;
INSERT INTO items (id, g) VALUES (1, 2);
COMMIT;
UPDATE items SET g = 1;
