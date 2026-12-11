CREATE TABLE public.items (id integer);

DO $$
BEGIN
  EXECUTE 'DROP TABLE public.items';
  RAISE EXCEPTION 'restore items';
EXCEPTION WHEN raise_exception THEN
  NULL;
END
$$;

CREATE TABLE IF NOT EXISTS public.items (id integer PRIMARY KEY);
