ALTER TABLE IF EXISTS public.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE public.items RENAME COLUMN g TO h;
UPDATE public.items SET h = 1;
UPDATE public.items SET g = 1;
