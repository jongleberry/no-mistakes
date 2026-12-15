CREATE TABLE app.items (id text PRIMARY KEY, g text);
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
SET search_path TO app, pg_temp;
DROP TABLE items;
CREATE TABLE app.items (id text PRIMARY KEY, g text);
SELECT id FROM items WHERE g = 'x';
DROP TABLE app.items;