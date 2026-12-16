CREATE TEMP TABLE items(active integer);
SELECT count(active) FROM items;
ALTER TABLE items ALTER COLUMN active TYPE integer USING active::integer;
SELECT count(active) FROM items;
