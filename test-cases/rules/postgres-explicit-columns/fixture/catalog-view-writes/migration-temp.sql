CREATE TEMP TABLE items (id integer);
ALTER TABLE items ADD COLUMN doubled integer;
UPDATE items SET doubled = 10 WHERE id = 1;
UPDATE public.items SET doubled = 10 WHERE id = 1;
DROP TABLE items;
ALTER TABLE items ADD COLUMN after_temp integer GENERATED ALWAYS AS (id + 1) STORED;
UPDATE items SET after_temp = 1 WHERE id = 1;
