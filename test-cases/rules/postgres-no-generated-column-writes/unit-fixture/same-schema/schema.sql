CREATE TABLE public.items (id int, g int);
SET search_path TO app, public;
ALTER TABLE IF EXISTS items ADD COLUMN IF NOT EXISTS g int GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE items SET SCHEMA public;
UPDATE public.items SET g = 1;
CREATE TABLE public.events (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
ALTER TABLE events SET SCHEMA public;
UPDATE public.events SET g = 1;
