SET search_path TO public;
CREATE TABLE public.readers (id integer PRIMARY KEY);
DO $$ BEGIN
  IF current_setting('migration.create_view', true) = 'on' THEN
    CREATE VIEW public.optional_view AS SELECT id FROM public.readers;
    CREATE VIEW public.replacement AS SELECT id FROM public.readers;
  END IF;
END $$;
DROP VIEW IF EXISTS replacement;
CREATE TABLE IF NOT EXISTS public.replacement (id integer);
