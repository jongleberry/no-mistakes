DROP VIEW public.items; CREATE TABLE IF NOT EXISTS public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED); UPDATE public.items SET g = 3;
