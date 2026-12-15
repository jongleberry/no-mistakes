CREATE TABLE IF NOT EXISTS public.next (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.next SET g = 2;
DROP TABLE public.next;
ALTER VIEW IF EXISTS public.old RENAME TO next;
