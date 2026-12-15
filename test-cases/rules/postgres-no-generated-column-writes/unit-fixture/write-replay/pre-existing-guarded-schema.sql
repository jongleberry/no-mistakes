CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 1;
ALTER VIEW IF EXISTS public.v SET SCHEMA archive;
