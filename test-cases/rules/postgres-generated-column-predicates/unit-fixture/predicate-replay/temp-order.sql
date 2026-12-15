CREATE TABLE app.items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TEMP TABLE extra (id text PRIMARY KEY, h text GENERATED ALWAYS AS (lower(id)) STORED);
SET search_path TO app, pg_temp;
DROP TABLE items;
SELECT id FROM pg_temp.items WHERE g = 'x';
SELECT id FROM extra WHERE h = 'y';