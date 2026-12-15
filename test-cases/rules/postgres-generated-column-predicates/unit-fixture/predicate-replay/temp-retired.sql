CREATE TABLE public.items (id text PRIMARY KEY, g text);
DROP TABLE items;
CREATE TEMP TABLE items (id text PRIMARY KEY, g text GENERATED ALWAYS AS (lower(id)) STORED);
CREATE TABLE archive.items (id text PRIMARY KEY, g text);
SELECT id FROM pg_temp.items WHERE g = 'a';
SET search_path TO public, pg_temp, archive;
DROP TABLE items;
SELECT id FROM items WHERE g = 'b';