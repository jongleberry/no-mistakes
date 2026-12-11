CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW public.reader_view AS SELECT id FROM public.readers;
DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.reader_view RENAME TO optional_view';
  END IF;
  IF current_setting('migration.drop_view', true) = 'on' THEN
    EXECUTE 'DROP VIEW IF EXISTS public.optional_view';
  END IF;
END $$;
