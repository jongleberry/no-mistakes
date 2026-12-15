CREATE TABLE IF NOT EXISTS public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.items SET g = 1;
DROP TABLE public.items;
ALTER VIEW public.items_view RENAME TO items;
