CREATE TABLE app.items (id text PRIMARY KEY);
ALTER TABLE app.items RENAME TO retired;
CREATE TEMP TABLE items (id text PRIMARY KEY);
SET search_path TO app, pg_temp;
ALTER TABLE items ADD COLUMN g text GENERATED ALWAYS AS (lower(id)) STORED;
SELECT id FROM pg_temp.items WHERE g = 'x';