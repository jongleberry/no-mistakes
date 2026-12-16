CREATE SCHEMA staging;
CREATE SCHEMA app;
CREATE TABLE public.items (id int, g int);
ALTER TABLE IF EXISTS staging.items SET SCHEMA app;
ALTER TABLE IF EXISTS app.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
SET search_path TO app, public;
UPDATE items SET g = 1;
