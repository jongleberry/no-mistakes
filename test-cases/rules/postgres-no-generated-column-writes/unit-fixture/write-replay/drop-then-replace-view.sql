CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 2;
DROP TABLE public.v;
CREATE OR REPLACE VIEW public.v AS SELECT 1 AS id;
