DROP TABLE IF EXISTS public.items, archive.items, pg_catalog.items;
SET search_path TO public, pg_catalog;
CREATE TABLE IF NOT EXISTS items (id int);
SET search_path TO public;
ALTER TABLE IF EXISTS items SET SCHEMA archive;
ALTER TABLE IF EXISTS archive.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE archive.items SET g = 1;

DROP TABLE IF EXISTS public.missing, archive.missing, pg_catalog.missing;
ALTER TABLE IF EXISTS missing SET SCHEMA archive;
ALTER TABLE IF EXISTS archive.missing ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE archive.missing SET g = 1;
