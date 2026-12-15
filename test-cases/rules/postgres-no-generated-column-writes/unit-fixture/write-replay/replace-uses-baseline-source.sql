CREATE TEMP TABLE seed (id int, g int);
SET search_path TO public, pg_temp;
CREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 1;
CREATE OR REPLACE VIEW v AS SELECT id, g FROM seed;
