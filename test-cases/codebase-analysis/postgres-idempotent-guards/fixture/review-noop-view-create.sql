CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW public.reader_view AS SELECT id FROM public.readers;

DO $$ BEGIN
  IF current_setting('migration.create_readers', true) = 'on' THEN
    CREATE TABLE IF NOT EXISTS public.reader_view (id integer);
  END IF;
END $$;
