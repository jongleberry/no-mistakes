CREATE TABLE items (id integer, derived integer GENERATED ALWAYS AS (id + 1) STORED);
DROP TABLE IF EXISTS pg_temp.items;
UPDATE items SET derived = 2;
