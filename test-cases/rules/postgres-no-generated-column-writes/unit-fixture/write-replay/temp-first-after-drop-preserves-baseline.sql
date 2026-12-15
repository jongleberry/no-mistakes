CREATE TEMP TABLE seed (id int);
DROP TABLE seed;
SET search_path TO pg_temp, public;
CREATE VIEW v AS SELECT 1;
CREATE TABLE IF NOT EXISTS public.v (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 1;
