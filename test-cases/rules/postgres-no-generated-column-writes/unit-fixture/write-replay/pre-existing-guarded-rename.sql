CREATE TABLE IF NOT EXISTS public.old_v (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
UPDATE public.old_v SET g = 1;
ALTER VIEW IF EXISTS public.old_v RENAME TO new_v;
