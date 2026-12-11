CREATE TABLE public.items (id integer);
CREATE TABLE public.readers (id integer);

DO $$
BEGIN
  IF current_setting('app.add_note', true) = 'yes' THEN
    ALTER TABLE public.items ADD COLUMN note text;
  END IF;
END
$$;

DO $$
BEGIN
  DROP TABLE public.items;
  RAISE EXCEPTION 'restore items';
EXCEPTION WHEN raise_exception THEN
  NULL;
END
$$;

CREATE TABLE IF NOT EXISTS public.items (id integer PRIMARY KEY);
