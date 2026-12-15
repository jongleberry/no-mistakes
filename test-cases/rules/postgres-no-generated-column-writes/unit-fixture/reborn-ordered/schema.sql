DROP TABLE IF EXISTS public.reborn;
SET search_path TO public, staging;
CREATE TABLE reborn (id int);
ALTER TABLE IF EXISTS public.reborn ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
UPDATE public.reborn SET g = 1;
