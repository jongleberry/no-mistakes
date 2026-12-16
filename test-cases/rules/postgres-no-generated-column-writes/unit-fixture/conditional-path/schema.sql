CREATE SCHEMA IF NOT EXISTS app;
CREATE TABLE public.items (id int, g int);
SET search_path TO app, public;
ALTER TABLE IF EXISTS items ADD COLUMN IF NOT EXISTS g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE items SET g = 1;
