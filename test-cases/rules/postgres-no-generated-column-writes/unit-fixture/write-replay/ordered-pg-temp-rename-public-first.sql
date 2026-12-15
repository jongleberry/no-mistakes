SET search_path TO public, pg_temp;
CREATE TEMP VIEW v AS SELECT 1;
CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 1;
ALTER VIEW v RENAME TO renamed_v;
