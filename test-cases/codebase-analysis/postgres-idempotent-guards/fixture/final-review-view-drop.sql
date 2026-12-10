CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW public.reader_view AS SELECT id FROM public.readers;
DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.reader_view RENAME TO former_reader_view';
  END IF;
END $$;
DO $$ BEGIN
  EXECUTE 'DROP VIEW IF EXISTS public.reader_view';
END $$;
CREATE TABLE IF NOT EXISTS public.reader_view (id integer);
