CREATE TABLE IF NOT EXISTS public.v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.v SET g = 1;
CREATE OR REPLACE VIEW public.v AS SELECT 2;
