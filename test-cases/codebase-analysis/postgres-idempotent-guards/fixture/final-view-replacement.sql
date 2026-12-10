CREATE TABLE public.readers (id integer PRIMARY KEY);
CREATE VIEW public.reader_view AS SELECT id FROM public.readers;

DO $$ BEGIN
  IF current_setting('migration.rename_view', true) = 'on' THEN
    EXECUTE 'ALTER VIEW public.reader_view RENAME TO renamed_readers';
  END IF;
END $$;

CREATE OR REPLACE VIEW public.renamed_readers AS SELECT id FROM public.readers;
