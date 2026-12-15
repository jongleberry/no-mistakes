CREATE TABLE public.items (id integer, g integer GENERATED ALWAYS AS (id + 1) STORED);
DO $$
BEGIN
  DROP TABLE public.items;
  CREATE TABLE public.items (id integer, g integer);
  UPDATE public.items SET g = 1;
  ROLLBACK;
END $$;
UPDATE public.items SET g = 1;
